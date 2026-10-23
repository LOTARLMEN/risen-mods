use super::*;
use crate::props::{ObjectBody, Properties, Property};

fn intern(strings: &mut Vec<String>, text: &str) -> StrRef {
    if let Some(i) = strings.iter().position(|s| s == text) {
        return StrRef(i as u16);
    }
    strings.push(text.into());
    StrRef((strings.len() - 1) as u16)
}
fn object(
    strings: &mut Vec<String>,
    class: &str,
    field: &str,
    text: &str,
    data: Vec<u8>,
) -> PropertyObject {
    let property = Property {
        name: intern(strings, field),
        ty: intern(strings, "bCString"),
        version: 30,
        value: intern(strings, text).0.to_le_bytes().to_vec(),
    };
    PropertyObject {
        version: 1,
        body: Some(ObjectBody {
            unknown1: 1,
            unknown2: 1,
            class: intern(strings, class),
            unknown3: 1,
            unknown4: 0,
            class_version: 1,
            unknown5: 201,
            props: Properties {
                version: 201,
                list: vec![property],
            },
            data: ClassData::Raw(data),
        }),
    }
}
fn fixture(images: &[(&str, &str, &str)]) -> Archive {
    let mut strings = vec!["IMC_Test.ximc".into(), "Unreferenced_Decoy_Icon".into()];
    let mut lists = Writer::default();
    lists.u32(images.len() as u32);
    for &(class, name, texture) in images {
        let image = object(&mut strings, class, "ImageName", name, vec![1, 0]);
        let mut data = Writer::default();
        data.u16(1);
        data.u32(1);
        image.write(&mut data);
        object(
            &mut strings,
            "eCGuiImageList2",
            "TextureName",
            texture,
            data.buf,
        )
        .write(&mut lists);
    }
    lists.u16(1);
    let collection = object(
        &mut strings,
        "eCGuiImageCollection2",
        "ImageCollectionName",
        "IMC_Test",
        lists.buf,
    );
    let mut body = Writer::default();
    body.bytes(b"V001");
    body.u8(1);
    body.u32(1);
    body.u32(0xabcdef01);
    body.u32(0x12345678);
    body.u16(0);
    collection.write(&mut body);
    Archive {
        version: 1,
        table_version: 1,
        body: body.buf,
        strings,
    }
}

#[test]
fn bitmap_names_come_from_images_not_arbitrary_library_strings() {
    let archive = fixture(&[
        ("eCGuiImage2", "IC_Test", "Atlas.dds"),
        ("eCGuiSplitImage2", "Frame.png", "Frame.tga"),
    ]);
    let bytes = archive.write();
    let library = Library::read(&bytes).unwrap();
    assert_eq!(library.texture("folder\\ic_TEST").unwrap(), "Atlas.dds");
    assert_eq!(library.texture("gui/FRAME.PNG").unwrap(), "Frame.tga");
    for name in [
        "Unreferenced_Decoy_Icon",
        "IMC_Test",
        "Atlas.dds",
        "Frame",
        "IC_Test.dds",
        "",
        "IC_Test\0",
        "\u{100}",
    ] {
        assert!(library.texture(name).is_err(), "{name:?}");
    }
    assert_eq!(archive.write(), bytes);
}

#[test]
fn duplicate_names_remain_ambiguous_even_in_the_same_atlas() {
    for second in ["Atlas.dds", "Other.dds"] {
        let archive = fixture(&[
            ("eCGuiImage2", "IC_Test", "Atlas.dds"),
            ("eCGuiImage2", "ic_TEST", second),
        ]);
        assert!(
            Library::read(&archive.write())
                .unwrap()
                .texture("IC_Test")
                .unwrap_err()
                .contains("ambiguous")
        );
    }
    let archive = fixture(&[("eCGuiImage2", "IC_Test", "")]);
    assert!(
        Library::read(&archive.write())
            .unwrap()
            .texture("IC_Test")
            .is_err()
    );
}

#[test]
fn layered_images_refuse_their_own_lookup_without_hiding_ordinary_images() {
    let archive = fixture(&[
        ("eCGuiImage2", "IC_Test", "Atlas.dds"),
        ("eCGuiLayeredImage2", "Composite", "Atlas.dds"),
    ]);
    let library = Library::read(&archive.write()).unwrap();
    assert_eq!(library.texture("IC_Test").unwrap(), "Atlas.dds");
    assert!(
        library
            .texture("Composite")
            .unwrap_err()
            .contains("layered")
    );
}

#[test]
fn incomplete_or_unreviewed_library_layouts_refuse() {
    let original = fixture(&[("eCGuiImage2", "IC_Test", "Atlas.dds")]);
    for cut in 0..original.body.len() {
        let mut archive = original.clone();
        archive.body.truncate(cut);
        assert!(Library::read(&archive.write()).is_err(), "cut={cut}");
    }
    for offset in [0, 4, 9 + 8] {
        let mut archive = original.clone();
        archive.body[offset] = 0xff;
        assert!(Library::read(&archive.write()).is_err(), "offset={offset}");
    }
    let mut archive = original.clone();
    archive.body[5..9].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Library::read(&archive.write()).is_err());
    let mut archive = original.clone();
    archive.body.push(0);
    assert!(Library::read(&archive.write()).is_err());
    let mut archive = original;
    *archive.body.last_mut().unwrap() = 1;
    assert!(Library::read(&archive.write()).is_err());
    for class in ["gCInteraction", "FutureGuiImage", ""] {
        assert!(Library::read(&fixture(&[(class, "IC_Test", "Atlas.dds")]).write()).is_err());
    }
}

#[test]
fn image_names_require_one_correctly_typed_property() {
    let mut strings = Vec::new();
    let mut image = object(
        &mut strings,
        "eCGuiImage2",
        "ImageName",
        "IC_Test",
        vec![1, 0],
    );
    assert_eq!(string(&image, &strings, "ImageName").unwrap(), "IC_Test");
    let body = image.body.as_mut().unwrap();
    body.props.list.push(body.props.list[0].clone());
    assert!(
        string(&image, &strings, "ImageName")
            .unwrap_err()
            .contains("duplicate")
    );
    let body = image.body.as_mut().unwrap();
    body.props.list.pop();
    body.props.list[0].ty = intern(&mut strings, "eCGuiBitmapProxy2");
    assert!(string(&image, &strings, "ImageName").is_err());
    image.body.as_mut().unwrap().props.list.clear();
    assert!(string(&image, &strings, "ImageName").is_err());
}

#[test]
fn gui_bitmap_resource_requires_the_library_entry_and_unique_mounted_atlas() {
    let root = std::env::temp_dir().join(format!(
        "risen-gui-bitmap-{}",
        crate::props::format_guid(&crate::lrent::new_guid(), true)
    ));
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::write(root.join("bin/mountlist_packed.ini"), "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/compiled/library\ndata/compiled/images\ndata/raw/gui2/imagelists\n").unwrap();
    let path = root.join(LIBRARY);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        path,
        fixture(&[("eCGuiImage2", "IC_Test", "Atlas.dds")]).write(),
    )
    .unwrap();
    let reference = ResourceRef {
        class_name: "gCItem_PS".into(),
        field: "IconImage".into(),
        kind: ResourceKind::GuiBitmap,
        name: "ic_test".into(),
    };
    let mut vfs = GameVfs::open(&root).unwrap();
    assert!(vfs.resource(&reference).is_err());
    let atlas = root.join("data/compiled/images/a/Atlas._ximg");
    std::fs::create_dir_all(atlas.parent().unwrap()).unwrap();
    std::fs::write(atlas, [0]).unwrap();
    let mut vfs = GameVfs::open(&root).unwrap();
    assert!(vfs.resource(&reference).unwrap().ends_with("a/Atlas._ximg"));
    let duplicate = root.join("data/compiled/images/b/Atlas._ximg");
    std::fs::create_dir_all(duplicate.parent().unwrap()).unwrap();
    std::fs::write(duplicate, [0]).unwrap();
    let mut vfs = GameVfs::open(&root).unwrap();
    assert!(vfs.resource(&reference).unwrap_err().contains("ambiguous"));
    let raw = root.join("data/raw/gui2/imagelists/new.ximc");
    std::fs::create_dir_all(raw.parent().unwrap()).unwrap();
    std::fs::write(raw, b"<xml/>").unwrap();
    let mut vfs = GameVfs::open(&root).unwrap();
    assert!(vfs.resource(&reference).unwrap_err().contains("raw XML"));
    let canonical = std::fs::canonicalize(root).unwrap();
    assert_eq!(
        canonical.parent().unwrap(),
        std::fs::canonicalize(std::env::temp_dir()).unwrap()
    );
    assert!(
        canonical
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("risen-gui-bitmap-")
    );
    std::fs::remove_dir_all(canonical).unwrap();
}
