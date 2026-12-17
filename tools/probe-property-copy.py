"""Isolated SharedBase copy wrappers with synthetic objects; never load Engine.dll.

The native library owns no synthetic allocations: Python keeps all buffers/callbacks
alive, and fake reference callbacks only count references. No game factory, property
setter, class-specific copy callback, resource operation or game process is called.
"""
import ctypes as c
import os
from pathlib import Path


def probe(binary):
    assert c.sizeof(c.c_void_p) == 8, 'Rev.2045 probes require a 64-bit Python process'
    kernel = c.WinDLL('kernel32', use_last_error=True)
    kernel.GetModuleHandleW.argtypes, kernel.GetModuleHandleW.restype = [c.c_wchar_p], c.c_void_p
    assert not kernel.GetModuleHandleW('Engine.dll'), 'Engine must not be loaded in the probe process'
    # Bypass the installed game loader's version.dll, as in the pure bounds probes.
    system_version = c.WinDLL(str(Path(os.environ['WINDIR']) / 'System32/version.dll'))
    shared = c.WinDLL(str(binary / 'SharedBase.dll'), winmode=0x1100)

    def native(name, result, *args):
        fn = getattr(shared, name)
        fn.restype, fn.argtypes = result, list(args)
        return fn

    copy = native('?CopyFrom@bCObjectBase@@UEAA?AW4bEDoNotOverwriteMethod@@AEBV1@_N@Z',
                  c.c_int, c.c_void_p, c.c_void_p, c.c_bool)
    clone = native('?Clone@bCObjectBase@@QEAAPEAV1@XZ', c.c_void_p, c.c_void_p)
    accessor_clone = native('?Clone@bCAccessorPropertyObject@@QEBA?AV1@XZ',
                            c.c_void_p, c.c_void_p, c.c_void_p)
    accessor_copy = native('?CopyFrom@bCAccessorPropertyObject@@QEAAXAEBV1@@Z',
                           None, c.c_void_p, c.c_void_p)
    accessor_destroy = native('??1bCAccessorPropertyObject@@QEAA@XZ', None, c.c_void_p)
    full_stub = getattr(shared, '?OnCopyFrom@bCObjectBase@@MEAA_NAEBV1@@Z')
    patch_stub = getattr(shared, '?OnCopyPatchableOnly@bCObjectBase@@MEAA_NAEBV1@@Z')

    class Fixture:
        def __init__(self, type_flags=0, callback_result=True, stubs=False):
            self.keep, self.events, self.refs = [], [], {}

            def buffer(size):
                obj = (c.c_ubyte * size)()
                self.keep.append(obj)
                return c.addressof(obj)

            def callback(result, args, fn):
                cb = c.WINFUNCTYPE(result, *args)(fn)
                self.keep.append(cb)
                return c.cast(cb, c.c_void_p).value

            self.kind, self.parent, self.vt = buffer(0x90), buffer(0x90), buffer(0x90)
            c.c_ubyte.from_address(self.kind + 0x68).value = type_flags
            for label in ('source', 'destination', 'old'):
                addr = buffer(0x40)
                setattr(self, label, addr)
                self.refs[addr] = 100
                c.c_void_p.from_address(addr).value = self.vt
                c.c_uint32.from_address(addr + 0x38).value = 0x12345678
            for i in range(6):
                c.c_uint32.from_address(self.source + 0x10 + i * 4).value = 10 + i
            self.labels = {self.source: 'source', self.destination: 'destination', self.old: 'old'}

            def ref(obj, delta):
                self.refs[obj] += delta
                self.events.append(('addref' if delta > 0 else 'release', self.labels[obj]))
                return self.refs[obj]

            def hook(obj, source, label):
                self.events.append((label, self.labels[obj], self.labels[source]))
                return callback_result

            def factory():
                self.events.append(('factory',))
                return self.destination

            slots = {
                0: callback(c.c_void_p, [c.c_void_p], lambda obj: self.kind),
                0x68: c.cast(copy, c.c_void_p).value,
                0x70: (c.cast(full_stub, c.c_void_p).value if stubs else
                       callback(c.c_bool, [c.c_void_p, c.c_void_p],
                                lambda obj, source: hook(obj, source, 'full'))),
                0x78: (c.cast(patch_stub, c.c_void_p).value if stubs else
                       callback(c.c_bool, [c.c_void_p, c.c_void_p],
                                lambda obj, source: hook(obj, source, 'patch'))),
                0x80: callback(c.c_uint32, [c.c_void_p], lambda obj: ref(obj, 1)),
                0x88: callback(c.c_uint32, [c.c_void_p], lambda obj: ref(obj, -1)),
            }
            for at, value in slots.items():
                c.c_void_p.from_address(self.vt + at).value = value
            c.c_void_p.from_address(self.kind + 0x40).value = callback(c.c_void_p, [], factory)

            # Four own descriptors and two inherited descriptors. Only bit1 is patchable.
            self.flags = [0, 1, 2, 3, 2, 0]
            for kind, indices in ((self.kind, range(4)), (self.parent, range(4, 6))):
                array = buffer(len(indices) * 8)
                c.c_void_p.from_address(kind + 8).value = array
                c.c_uint32.from_address(kind + 0x10).value = len(indices)
                for at, i in enumerate(indices):
                    desc, vt = buffer(0x30), buffer(0x60)

                    def property_copy(descriptor, obj, source, i=i):
                        self.events.append(('property', i, self.labels[obj], self.labels[source]))
                        c.c_uint32.from_address(obj + 0x10 + i * 4).value = (
                            c.c_uint32.from_address(source + 0x10 + i * 4).value)
                        return 0  # The wrapper does not propagate descriptor return values.

                    c.c_void_p.from_address(vt + 0x58).value = callback(
                        c.c_int, [c.c_void_p, c.c_void_p, c.c_void_p], property_copy)
                    c.c_void_p.from_address(desc).value = vt
                    c.c_ubyte.from_address(desc + 0x24).value = self.flags[i]
                    c.c_void_p.from_address(array + at * 8).value = desc
            c.c_void_p.from_address(self.kind + 0x18).value = self.parent

        def values(self, obj):
            return [c.c_uint32.from_address(obj + 0x10 + i * 4).value for i in range(6)]

        def check_marker(self):
            assert c.c_uint32.from_address(self.destination + 0x38).value == 0x12345678

        def accessor(self, type_ptr, object_ptr):
            a = (c.c_void_p * 2)(type_ptr, object_ptr)
            self.keep.append(a)
            return a

    cases = []
    for type_flags in (0, 1):
        for mode in (False, True):
            for returned in (False, True):
                f = Fixture(type_flags, returned)
                result = copy(f.destination, f.source, mode)
                expected = [] if type_flags else ([2, 3, 4] if mode else list(range(6)))
                properties = [e[1] for e in f.events if e[0] == 'property']
                hooks = [e[0] for e in f.events if e[0] in ('full', 'patch')]
                assert result == 1 and properties == expected and hooks == ['patch' if mode else 'full']
                assert f.values(f.destination) == [10+i if i in expected else 0 for i in range(6)]
                assert f.refs == {f.source: 100, f.destination: 100, f.old: 100}
                # Every selected property precedes the class callback; no destination reset.
                assert f.events[-1][0] == hooks[0]
                f.check_marker()
                cases.append(dict(operation='object_copy', type_flags=type_flags, patch_only=mode,
                                  callback_return=returned, result=result, properties=properties,
                                  events=f.events, values=f.values(f.destination)))
    for mode in (False, True):
        f = Fixture(stubs=True)
        assert copy(f.destination, f.source, mode) == 1
        assert not any(e[0] in ('full', 'patch') for e in f.events)
        f.check_marker()
        cases.append(dict(operation='base_stub_copy', patch_only=mode, events=f.events))
    for flags in (0, 1):
        f = Fixture(type_flags=flags)
        result = clone(f.source)
        assert result == (f.destination if flags == 0 else None)
        assert [e[0] for e in f.events if e[0] in ('factory', 'full', 'patch')] == (
            ['factory', 'full'] if flags == 0 else [])
        f.check_marker()
        cases.append(dict(operation='object_clone', type_flags=flags,
                          result='destination' if result else None, events=f.events))
    for failure in ('absent_factory', 'null_factory_result'):
        f = Fixture()
        c.c_void_p.from_address(f.kind + 0x40).value = None
        # Keep this null-return callback alive, just as every other callback above.
        if failure == 'null_factory_result':
            null_factory = c.WINFUNCTYPE(c.c_void_p)(lambda: None)
            f.keep.append(null_factory)
            c.c_void_p.from_address(f.kind + 0x40).value = c.cast(null_factory, c.c_void_p).value
        assert clone(f.source) is None and not f.events
        cases.append(dict(operation='object_clone_failure', failure=failure))
    for flags in (0, 1):
        f = Fixture(type_flags=flags, callback_result=False)
        a = f.accessor(f.kind, f.source)
        out = (c.c_void_p * 2)()
        result = accessor_clone(a, out)
        assert result == c.addressof(out) and list(out) == [f.kind, f.destination]
        expected = [] if flags else list(range(6))
        assert [e[1] for e in f.events if e[0] == 'property'] == expected
        assert [e[0] for e in f.events if e[0] in ('factory', 'full', 'patch')] == ['factory', 'full']
        # Clone transfers the factory-owned reference, rather than retaining an extra one.
        assert f.refs[f.destination] == 100
        accessor_destroy(out)
        assert f.refs[f.destination] == 99
        f.check_marker()
        cases.append(dict(operation='accessor_clone', type_flags=flags, callback_return=False,
                          properties=expected, events=f.events))
    for has_type, has_object in ((False, False), (True, False), (False, True)):
        f = Fixture()
        a = f.accessor(f.kind if has_type else None, f.source if has_object else None)
        out = (c.c_void_p * 2)()
        assert accessor_clone(a, out) == c.addressof(out) and list(out) == [None, None]
        assert not f.events
        cases.append(dict(operation='empty_accessor_clone', has_type=has_type, has_object=has_object))
    for self_copy in (False, True):
        f = Fixture()
        a = f.accessor(f.kind, f.source)
        out = a if self_copy else f.accessor(f.parent, f.old)
        before = f.values(f.source), f.values(f.old)
        accessor_copy(out, a)
        assert list(out) == [f.kind, f.source]
        assert before == (f.values(f.source), f.values(f.old))
        assert f.events == [('addref', 'source'), ('release', 'source' if self_copy else 'old')]
        assert f.refs[f.source] == (100 if self_copy else 101)
        assert f.refs[f.old] == (100 if self_copy else 99)
        cases.append(dict(operation='accessor_rebind', self_copy=self_copy, events=f.events))
    f = Fixture()
    a, out = f.accessor(None, None), f.accessor(f.parent, f.old)
    accessor_copy(out, a)
    assert list(out) == [None, None] and f.events == [('release', 'old')]
    assert f.refs[f.old] == 99
    cases.append(dict(operation='empty_accessor_rebind', events=f.events))
    # Keep the preloaded system module referenced until all native calls have finished.
    assert system_version._handle and shared._handle
    assert not kernel.GetModuleHandleW('Engine.dll'), 'The probe must not load Engine'
    return cases
