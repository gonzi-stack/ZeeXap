use std::error::Error;
use std::path::{Path, PathBuf};

const RES_ENTRY_HEADER_SIZE: u32 = 32;
const RES_RT_ICON: u32 = 3;
const RES_RT_GROUP_ICON: u32 = 14;
const RES_LANGUAGE_ID: u16 = 0x0409;
const RES_ICON_MEMORY_FLAGS: u16 = 0x1010;
const RES_GROUP_MEMORY_FLAGS: u16 = 0x1030;
const RES_ORDINAL_MARK: u32 = 0xFFFF;
const DEFAULT_ICON_PLANES: u16 = 1;
const RES_GROUP_ICON_NAME: u32 = 1;
const ICO_HEADER_SIZE: usize = 6;
const ICO_ENTRY_SIZE: usize = 16;
const ICO_ALIGNMENT: usize = 4;

struct IconImage {
    width: u8,
    height: u8,
    color_count: u8,
    planes: u16,
    bit_count: u16,
    bytes: Vec<u8>,
}

fn read_word(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([data[offset], data[offset + 1]])
}

fn read_dword(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

fn read_icon_images(path: &Path) -> Result<Vec<IconImage>, Box<dyn Error>> {
    let data = std::fs::read(path)?;

    if data.len() < ICO_HEADER_SIZE {
        return Err(format!("{} no es un icono valido", path.display()).into());
    }

    let count = read_word(&data, 4) as usize;
    let mut images = Vec::with_capacity(count);

    for index in 0..count {
        let offset = ICO_HEADER_SIZE + index * ICO_ENTRY_SIZE;

        if offset + ICO_ENTRY_SIZE > data.len() {
            return Err(format!("{} tiene entradas truncadas", path.display()).into());
        }

        let size = read_dword(&data, offset + 8) as usize;
        let start = read_dword(&data, offset + 12) as usize;

        if start + size > data.len() {
            return Err(format!("{} tiene imagenes truncadas", path.display()).into());
        }

        images.push(IconImage {
            width: data[offset],
            height: data[offset + 1],
            color_count: data[offset + 2],
            planes: read_word(&data, offset + 4),
            bit_count: read_word(&data, offset + 6),
            bytes: data[start..start + size].to_vec(),
        });
    }

    Ok(images)
}

fn icon_planes(image: &IconImage) -> u16 {
    match image.planes {
        0 => DEFAULT_ICON_PLANES,
        planes => planes,
    }
}

fn build_group_icon(images: &[IconImage]) -> Vec<u8> {
    let mut group = Vec::new();

    group.extend(0u16.to_le_bytes());
    group.extend(1u16.to_le_bytes());
    group.extend((images.len() as u16).to_le_bytes());

    for (index, image) in images.iter().enumerate() {
        group.push(image.width);
        group.push(image.height);
        group.push(image.color_count);
        group.push(0);
        group.extend(icon_planes(image).to_le_bytes());
        group.extend(image.bit_count.to_le_bytes());
        group.extend((image.bytes.len() as u32).to_le_bytes());
        group.extend(((index + 1) as u16).to_le_bytes());
    }

    group
}

fn ordinal_id(id: u32) -> u32 {
    (id << 16) | RES_ORDINAL_MARK
}

fn push_resource(
    res: &mut Vec<u8>,
    resource_type: u32,
    name: u32,
    memory_flags: u16,
    bytes: &[u8],
) {
    res.extend((bytes.len() as u32).to_le_bytes());
    res.extend(RES_ENTRY_HEADER_SIZE.to_le_bytes());
    res.extend(ordinal_id(resource_type).to_le_bytes());
    res.extend(ordinal_id(name).to_le_bytes());
    res.extend(0u32.to_le_bytes());
    res.extend(memory_flags.to_le_bytes());
    res.extend(RES_LANGUAGE_ID.to_le_bytes());
    res.extend(0u32.to_le_bytes());
    res.extend(0u32.to_le_bytes());
    res.extend(bytes);

    let aligned = res.len().next_multiple_of(ICO_ALIGNMENT);
    res.resize(aligned, 0);
}

fn build_file_header() -> Vec<u8> {
    let mut header = vec![0u8; RES_ENTRY_HEADER_SIZE as usize];

    header[4..8].copy_from_slice(&RES_ENTRY_HEADER_SIZE.to_le_bytes());
    header[8..10].copy_from_slice(&(RES_ORDINAL_MARK as u16).to_le_bytes());
    header[12..14].copy_from_slice(&(RES_ORDINAL_MARK as u16).to_le_bytes());

    header
}

fn build_resource(images: &[IconImage]) -> Vec<u8> {
    let mut res = build_file_header();

    for (index, image) in images.iter().enumerate() {
        let name = (index + 1) as u32;

        push_resource(&mut res, RES_RT_ICON, name, RES_ICON_MEMORY_FLAGS, &image.bytes);
    }

    push_resource(
        &mut res,
        RES_RT_GROUP_ICON,
        RES_GROUP_ICON_NAME,
        RES_GROUP_MEMORY_FLAGS,
        &build_group_icon(images),
    );

    res
}

fn write_resource(images: &[IconImage]) -> Result<PathBuf, Box<dyn Error>> {
    let out_dir = std::env::var("OUT_DIR")?;
    let target = PathBuf::from(out_dir).join("zeexap-icon.res");

    std::fs::write(&target, build_resource(images))?;

    Ok(target)
}

fn embed_icon() -> Result<(), Box<dyn Error>> {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")?;
    let icon = Path::new(&manifest_dir).join("../../assets/zeexap.ico");

    println!("cargo:rerun-if-changed={}", icon.display());

    let images = read_icon_images(&icon)?;
    let resource = write_resource(&images)?;

    println!("cargo:rustc-link-arg-bins={}", resource.display());

    Ok(())
}
