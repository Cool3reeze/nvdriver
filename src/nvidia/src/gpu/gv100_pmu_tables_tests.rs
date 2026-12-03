use super::*;
extern crate std;
use std::vec;
use std::vec::Vec;

/// Builds every group into a buffer laid out like the super-surface.
fn build(vb: &Vbios<'_>) -> Vec<(usize, Vec<u8>)> {
    let mut out = Vec::new();
    for (i, g) in GROUPS.iter().enumerate() {
        let mut buf = vec![0u8; g.region as usize];
        emit(vb, i, &mut |at, byte| buf[at as usize] = byte).expect("group builds");
        out.push((g.surface as usize, buf));
    }
    out
}

/// Bytes that differ from stock on the reference card: none since 3 Dec (all nine
/// groups byte-identical; several fields are [O] constants, see the module).
const UNRESOLVED_BYTES: usize = 0;

/// Needs the reference card's VBIOS and stock super-surface (not in the repo; stock bytes
/// are not redistributed): NV_RS_V100_VBIOS=<vbios.rom> NV_RS_V100_SURF=<surface.bin>,
/// the surface being the super-surface read back after stock's ninth group SET.
/// The legacy image is 0xe400 bytes and the extended image starts at 0x1fc00 there.
#[test]
fn matches_reference_stock_surface_when_fixture_present() {
    let (Ok(rom), Ok(surf)) = (
        std::env::var("NV_RS_V100_VBIOS"),
        std::env::var("NV_RS_V100_SURF"),
    ) else {
        return;
    };
    let rom = std::fs::read(rom).unwrap();
    let surf = std::fs::read(surf).unwrap();
    let bit = (0..rom.len() - 4)
        .find(|&i| &rom[i..i + 4] == b"BIT\0")
        .unwrap() as u32
        - 2;
    let vb = Vbios::new(&rom, bit, 0xe400, 0x1fc00 - 0xe400).expect("BIT 'P' found");
    let mut differ = 0;
    for ((surface, buf), g) in build(&vb).iter().zip(GROUPS.iter()) {
        let d = buf
            .iter()
            .zip(&surf[*surface..*surface + buf.len()])
            .filter(|(a, b)| a != b)
            .count();
        std::println!("class {:02x}: {} bytes differ of {}", g.class, d, buf.len());
        differ += d;
    }
    assert_eq!(differ, UNRESOLVED_BYTES);
}

#[test]
fn refuses_an_empty_image_without_panicking() {
    let rom = [0u8; 64];
    assert!(Vbios::new(&rom, 0, 0, 0).is_none());
}

#[test]
fn writes_stay_inside_each_region() {
    // A BIT header with one 'P' v2 token pointing at a 'P' table whose every slot points
    // to junk: emit must refuse or stay in bounds, never panic.
    let mut rom = vec![0xffu8; 0x400];
    rom[0..12].copy_from_slice(&[0xff, 0xb8, b'B', b'I', b'T', 0, 0, 0, 12, 6, 1, 0]);
    rom[12..18].copy_from_slice(&[0x50, 2, 0x80, 0, 0x40, 0]);
    let vb = Vbios::new(&rom, 0, 0x400, 0).expect("token found");
    for (i, g) in GROUPS.iter().enumerate() {
        let mut max = 0u32;
        let _ = emit(&vb, i, &mut |at, _| max = max.max(at));
        assert!(max < g.region);
    }
}

/// Stock's twelve recorded requests (the nine SETs and three PWR_DEVICE copy-outs) have
/// these non-zero bytes and lengths, nothing else. [O]
#[test]
fn requests_match_the_recorded_stock_requests() {
    let stock: [(usize, u8, u8, u8); 10] = [
        (0x434, 0x13, 0x1c, 0),
        (0x124, 0x13, 0x1b, 0),
        (0x1f4, 0x13, 0x19, 0),
        (0x124, 0x13, 0x1a, 0),
        (0x24, 0x18, 0x2a, 0),
        (0x44, 0x18, 0x26, 0),
        (0x404, 0x18, 0x27, 0),
        (0x164, 0x18, 0x28, 0),
        (0x1f4, 0x18, 0x29, 0),
        (0x74, 0x18, 0x28, 1),
    ];
    for (cmd, &(len, unit, class, copy_out)) in stock.iter().enumerate() {
        assert_eq!(request_len(cmd), Some(len), "cmd {cmd}");
        assert!(len <= REQUEST_MAX);
        for i in 0..len {
            let want = match i {
                1 => unit,
                4 => 0x1b,
                0x10 => class,
                0x11 => copy_out,
                _ => 0,
            };
            assert_eq!(request_byte(cmd, i), want, "cmd {cmd} byte {i:#x}");
        }
    }
    assert_eq!(request_len(COPY_OUT_CMD + 1), None);
}

/// Stock's copy-out region on the reference card has exactly nine non-zero bytes. [O]
#[test]
fn copy_out_region_matches_the_recorded_stock_span() {
    let mut nonzero = Vec::new();
    for i in 0..COPY_OUT.region as usize {
        let b = copy_out_byte(0x83, 7, i);
        if b != 0 {
            nonzero.push((i, b));
        }
    }
    assert_eq!(
        nonzero,
        vec![
            (0, 0x01),
            (1, 0xff),
            (2, 0x28),
            (4, 0x08),
            (8, 0x83),
            (0xc10, 0x01),
            (0xc11, 0xff),
            (0xc12, 0xff),
            (0xc14, 0x07),
        ]
    );
}

#[test]
fn status_shape_matches_reference_card_when_fixture_present() {
    let Ok(rom) = std::env::var("NV_RS_V100_VBIOS") else {
        return;
    };
    let rom = std::fs::read(rom).unwrap();
    let bit = (0..rom.len() - 4)
        .find(|&i| &rom[i..i + 4] == b"BIT\0")
        .unwrap() as u32
        - 2;
    let vb = Vbios::new(&rom, bit, 0xe400, 0x1fc00 - 0xe400).unwrap();
    assert_eq!(pwr_device_status_shape(&vb), Some((0x83, 7)));
}
