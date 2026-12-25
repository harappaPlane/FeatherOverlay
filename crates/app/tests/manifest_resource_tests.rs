use std::fs;
use std::path::PathBuf;

#[test]
fn app_manifest_declares_per_monitor_v2_and_as_invoker_without_ui_access() {
    let manifest_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("app.manifest");
    let xml = fs::read_to_string(&manifest_path).expect("read crates/app/app.manifest");

    assert!(
        xml.contains("PerMonitorV2"),
        "app.manifest must declare PerMonitorV2 DPI awareness"
    );
    assert!(
        xml.contains(r#"level="asInvoker""#),
        "app.manifest must specify requestedExecutionLevel level=\"asInvoker\""
    );
    assert!(
        !xml.contains(r#"uiAccess="true""#),
        "app.manifest must NOT enable uiAccess=\"true\""
    );
    assert!(
        xml.contains("8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a"),
        "app.manifest must declare Windows 10/11 compatibility GUID"
    );
}

fn extract_pe_rsrc_section(pe: &[u8]) -> &[u8] {
    assert!(pe.len() >= 0x40 && &pe[0..2] == b"MZ", "valid DOS header");
    let pe_off = u32::from_le_bytes(pe[0x3c..0x40].try_into().expect("e_lfanew")) as usize;
    assert_eq!(&pe[pe_off..pe_off + 4], b"PE\0\0", "valid PE signature");

    let coff = pe_off + 4;
    let num_sections = u16::from_le_bytes(pe[coff + 2..coff + 4].try_into().unwrap()) as usize;
    let opt_hdr_size = u16::from_le_bytes(pe[coff + 16..coff + 18].try_into().unwrap()) as usize;
    let sec_table = coff + 20 + opt_hdr_size;

    for i in 0..num_sections {
        let entry = sec_table + i * 40;
        let name = &pe[entry..entry + 8];
        if name == b".rsrc\0\0\0" {
            let raw_size =
                u32::from_le_bytes(pe[entry + 16..entry + 20].try_into().unwrap()) as usize;
            let raw_ptr =
                u32::from_le_bytes(pe[entry + 20..entry + 24].try_into().unwrap()) as usize;
            return &pe[raw_ptr..raw_ptr + raw_size];
        }
    }
    panic!("PE binary is missing a .rsrc section for the embedded manifest");
}

#[test]
fn feather_overlay_exe_embeds_manifest_in_pe_resource_section() {
    let exe_path = PathBuf::from(env!("CARGO_BIN_EXE_FeatherOverlay"));
    let exe_bytes = fs::read(&exe_path).expect("read compiled FeatherOverlay.exe");
    let rsrc = extract_pe_rsrc_section(&exe_bytes);

    let start_tag = b"<assembly";
    let end_tag = b"</assembly>";
    let start = rsrc
        .windows(start_tag.len())
        .position(|w| w == start_tag)
        .expect("embedded XML <assembly> manifest must exist inside PE .rsrc section");
    let rel_end = rsrc[start..]
        .windows(end_tag.len())
        .position(|w| w == end_tag)
        .expect("embedded XML manifest must close with </assembly>");
    let xml = std::str::from_utf8(&rsrc[start..start + rel_end + end_tag.len()])
        .expect("embedded manifest XML must be valid UTF-8");

    assert!(
        xml.contains("PerMonitorV2"),
        "embedded manifest must declare PerMonitorV2 DPI awareness"
    );
    assert!(
        xml.contains(r#"level="asInvoker""#),
        "embedded manifest must declare level=\"asInvoker\""
    );
    assert!(
        !xml.contains(r#"uiAccess="true""#),
        "embedded manifest must NOT contain uiAccess=\"true\""
    );
    assert!(
        xml.contains("8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a"),
        "embedded manifest must declare Windows 10/11 compatibility GUID"
    );
}
