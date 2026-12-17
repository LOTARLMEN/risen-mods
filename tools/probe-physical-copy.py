"""Probe SharedBase binding/notifications using synthetic physical-field descriptors.

All allocations, property copying, class callbacks and ref counts are Python fixtures.
Engine is never loaded; concrete Engine implementations are checked only as PE bytes.
"""
import ctypes as c
import os
from pathlib import Path


def probe(binary, classes):
    assert c.sizeof(c.c_void_p) == 8
    kernel = c.WinDLL('kernel32', use_last_error=True)
    kernel.GetModuleHandleW.argtypes, kernel.GetModuleHandleW.restype = [c.c_wchar_p], c.c_void_p
    assert not kernel.GetModuleHandleW('Engine.dll')
    version = c.WinDLL(str(Path(os.environ['WINDIR']) / 'System32/version.dll'))
    shared = c.WinDLL(str(binary / 'SharedBase.dll'), winmode=0x1100)

    def native(name, result, *args):
        fn = getattr(shared, name)
        fn.argtypes, fn.restype = list(args), result
        return fn

    bind = native('?BindPOType@bCObjectBase@@UEAA?AW4bEResult@@XZ', c.c_int, c.c_void_p)
    copy = native('?CopyFrom@bCObjectBase@@UEAA?AW4bEDoNotOverwriteMethod@@AEBV1@_N@Z',
                  c.c_int, c.c_void_p, c.c_void_p, c.c_bool)
    enter = native('?NotifyPropertyValueChangedEnterEx@bCObjectBase@@UEAA_NPEBD_N@Z',
                   c.c_bool, c.c_void_p, c.c_char_p, c.c_bool)
    leave = native('?NotifyPropertyValueChangedExitEx@bCObjectBase@@UEAA_NPEBD_N@Z',
                   c.c_bool, c.c_void_p, c.c_char_p, c.c_bool)

    class Fixture:
        def __init__(self, fields, parent_fields=(), type_flags=0, create_result=True,
                     post_result=True, notify_result=False, post_stub=False, notify_stubs=False):
            self.keep, self.events, self.refs = [], [], {}
            self.fields = list(fields) + list(parent_fields)
            self.kind, self.parent, self.vt = self.buffer(0x90), self.buffer(0x90), self.buffer(0xd0)
            self.obj, self.source = self.buffer(0x130), self.buffer(0x130)
            c.memset(self.obj, 0xa5, 0x130)
            c.memset(self.source, 0x6b, 0x130)
            for obj in (self.obj, self.source):
                self.refs[obj] = 100
                self.pointer(obj, self.vt)
            c.c_ubyte.from_address(self.kind + 0x68).value = type_flags
            c.c_int.from_address(self.obj + 0x120).value = 0

            def ref(obj, delta):
                self.refs[obj] += delta
                return self.refs[obj]

            def lifecycle(obj, label, returned):
                self.events.append([label])
                return returned

            def notify(obj, name, flag, label):
                self.events.append([label, name.decode('ascii'), bool(flag)])
                return notify_result

            for slot, ptr in {
                0: self.callback(c.c_void_p, [c.c_void_p], lambda obj: self.kind),
                0x58: self.callback(c.c_int, [c.c_void_p], lambda obj: lifecycle(obj, 'create', create_result)),
                0x70: self.address('?OnCopyFrom@bCObjectBase@@MEAA_NAEBV1@@Z'),
                0x78: self.address('?OnCopyPatchableOnly@bCObjectBase@@MEAA_NAEBV1@@Z'),
                0x80: self.callback(c.c_uint32, [c.c_void_p], lambda obj: ref(obj, 1)),
                0x88: self.callback(c.c_uint32, [c.c_void_p], lambda obj: ref(obj, -1)),
                0xa0: (self.address('?PostInitializeProperties@bCObjectBase@@UEAA?AW4bEResult@@XZ') if post_stub else
                       self.callback(c.c_int, [c.c_void_p], lambda obj: lifecycle(obj, 'post', post_result))),
                0xb0: c.cast(enter, c.c_void_p).value,
                0xb8: c.cast(leave, c.c_void_p).value,
                0xc0: (self.address('?OnNotifyPropertyValueChangedEnterEx@bCObjectBase@@MEAA_NPEBD_N@Z') if notify_stubs else
                       self.callback(c.c_bool, [c.c_void_p, c.c_char_p, c.c_bool],
                                     lambda obj, name, flag: notify(obj, name, flag, 'enter'))),
                0xc8: (self.address('?OnNotifyPropertyValueChangedExitEx@bCObjectBase@@MEAA_NPEBD_N@Z') if notify_stubs else
                       self.callback(c.c_bool, [c.c_void_p, c.c_char_p, c.c_bool],
                                     lambda obj, name, flag: notify(obj, name, flag, 'exit'))),
            }.items():
                self.pointer(self.vt + slot, ptr)
            for kind, fs in ((self.kind, fields), (self.parent, parent_fields)):
                array = self.buffer(max(1, len(fs)) * 8)
                self.pointer(kind + 8, array)
                c.c_uint32.from_address(kind + 0x10).value = len(fs)
                for i, f in enumerate(fs):
                    desc, vt = self.buffer(0x40), self.buffer(0x60)

                    def initialize(descriptor, obj, name=f['name']):
                        self.events.append(['bind', name])

                    def property_copy(descriptor, obj, source, field=f):
                        name = field['name'].encode('ascii')
                        self.events.append(['copy', field['name']])
                        # The Engine setter's sequence is reviewed statically; this is its fixture.
                        enter(obj, name, False)
                        c.memmove(obj + field['value_offset'], source + field['value_offset'], field['width'])
                        leave(obj, name, False)
                        return False

                    self.pointer(vt + 0x20, self.callback(None, [c.c_void_p, c.c_void_p], initialize))
                    self.pointer(vt + 0x58, self.callback(c.c_bool, [c.c_void_p, c.c_void_p, c.c_void_p], property_copy))
                    self.pointer(desc, vt)
                    c.c_ubyte.from_address(desc + 0x24).value = f['flags']
                    self.pointer(array + i * 8, desc)
            self.pointer(self.kind + 0x18, self.parent)

        def address(self, symbol):
            return c.cast(getattr(shared, symbol), c.c_void_p).value

        def buffer(self, size):
            buf = (c.c_ubyte * size)()
            self.keep.append(buf)
            return c.addressof(buf)

        def callback(self, result, args, fn):
            cb = c.WINFUNCTYPE(result, *args)(fn)
            self.keep.append(cb)
            return c.cast(cb, c.c_void_p).value

        @staticmethod
        def pointer(at, value):
            c.c_void_p.from_address(at).value = value

    cases = []
    fake_fields = [dict(name=f'field{i}', flags=i, value_offset=0x30+i*4, width=4) for i in range(4)]
    for flags in (0, 1):
        for created in (False, True):
            for posted in (False, True):
                f = Fixture(fake_fields[:2], fake_fields[2:], type_flags=flags,
                            create_result=created, post_result=posted)
                before = c.string_at(f.obj, 0x130)
                result = bind(f.obj)
                assert result == 1
                assert f.events == [['bind', f'field{i}'] for i in range(4)] + [['create'], ['post']]
                assert f.refs[f.obj] == 100 and c.string_at(f.obj, 0x130) == before
                cases.append(dict(operation='bind', type_flags=flags, create_return=created,
                                  post_return=posted, result=result, events=f.events))
    for returned in (False, True):
        for flag in (False, True):
            f = Fixture([], notify_result=returned)
            assert bool(enter(f.obj, b'Group', flag)) == returned
            assert bool(leave(f.obj, b'Group', flag)) == returned
            assert f.events == [['enter', 'Group', flag], ['exit', 'Group', flag]]
            cases.append(dict(operation='notify', callback_return=returned, flag=flag, events=f.events))
    f = Fixture([], post_stub=True, notify_stubs=True)
    assert bind(f.obj) == 1 and f.events == [['create']]
    cases.append(dict(operation='base_post_stub', events=f.events.copy()))
    f.events.clear()
    assert enter(f.obj, b'Group', False) and leave(f.obj, b'Group', False) and not f.events
    cases.append(dict(operation='base_notify_stubs', events=[]))
    for cls, info in classes.items():
        parent = classes['eCRigidBodyBase_PS']['fields'] if cls == 'eCRigidBody_PS' else []
        for patch_only in (False, True):
            f = Fixture(info['fields'], parent, notify_result=False)
            before, source = c.string_at(f.obj, 0x130), c.string_at(f.source, 0x130)
            result = copy(f.obj, f.source, patch_only)
            fields = [field for field in f.fields if not patch_only or field['flags'] & 2]
            expected = bytearray(before)
            for field in fields:
                at, width = field['value_offset'], field['width']
                expected[at:at+width] = source[at:at+width]
            assert c.string_at(f.obj, 0x130) == expected and result == 1
            assert f.events == [event for field in fields for event in (
                ['copy', field['name']], ['enter', field['name'], False], ['exit', field['name'], False])]
            assert f.refs[f.obj] == 100
            cases.append(dict(operation='physical_descriptor_fixture', class_name=cls,
                              patch_only=patch_only, copied=[field['name'] for field in fields],
                              result=result, retained_unrelated_bytes=True, events=f.events))
    assert version._handle and shared._handle and not kernel.GetModuleHandleW('Engine.dll')
    return cases
