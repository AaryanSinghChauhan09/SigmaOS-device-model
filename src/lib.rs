#![forbid(unsafe_code)]
//! SigmaOS-device-model — hardware device model inspector.
//!
//! Reads DMI (/sys/class/dmi/id/*), device tree (/proc/device-tree
//! model), and PCI device classes; produces a hardware inventory.

use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct Hardware {
    pub sys_vendor: Option<String>,
    pub product_name: Option<String>,
    pub product_version: Option<String>,
    pub board_name: Option<String>,
    pub bios_vendor: Option<String>,
    pub bios_version: Option<String>,
    pub bios_date: Option<String>,
    pub chassis_type: Option<String>,
    pub product_uuid: Option<String>,
    pub dt_model: Option<String>,
    pub dt_compatible: Vec<String>,
    pub cpu_count: usize,
    pub mem_total_kb: u64,
}

fn read_trim(p: &Path) -> Option<String> {
    std::fs::read_to_string(p)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Collect DMI fields from sysfs root (e.g. /sys/class/dmi/id).
pub fn dmi(sys_root: &Path) -> Hardware {
    let id = sys_root.join("class/dmi/id");
    Hardware {
        sys_vendor: read_trim(&id.join("sys_vendor")),
        product_name: read_trim(&id.join("product_name")),
        product_version: read_trim(&id.join("product_version")),
        board_name: read_trim(&id.join("board_name")),
        bios_vendor: read_trim(&id.join("bios_vendor")),
        bios_version: read_trim(&id.join("bios_version")),
        bios_date: read_trim(&id.join("bios_date")),
        chassis_type: read_trim(&id.join("chassis_type")),
        product_uuid: read_trim(&id.join("product_uuid")),
        ..Default::default()
    }
}

/// Device tree model + compatible strings.
pub fn device_tree(proc_root: &Path) -> (Option<String>, Vec<String>) {
    let dt = proc_root.join("device-tree");
    let model = std::fs::read(dt.join("model"))
        .ok()
        .map(|b| {
            // model is a NUL-terminated string, may have \0 separators
            String::from_utf8_lossy(&b)
                .split('\0')
                .next()
                .unwrap_or("")
                .trim()
                .to_string()
        })
        .filter(|s| !s.is_empty());
    let compatible = std::fs::read(dt.join("compatible"))
        .ok()
        .map(|b| {
            b.split(|&c| c == 0)
                .filter(|s| !s.is_empty())
                .map(|s| String::from_utf8_lossy(s).to_string())
                .collect()
        })
        .unwrap_or_default();
    (model, compatible)
}

/// CPU count from /proc/cpuinfo processor lines or /sys/devices/system/cpu.
pub fn cpu_count(proc_root: &Path, sys_root: &Path) -> usize {
    if let Ok(t) = std::fs::read_to_string(proc_root.join("cpuinfo")) {
        let n = t.lines().filter(|l| l.starts_with("processor")).count();
        if n > 0 {
            return n;
        }
    }
    std::fs::read_dir(sys_root.join("devices/system/cpu"))
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().into_owned();
                    n.starts_with("cpu") && n[3..].chars().all(|c| c.is_ascii_digit())
                })
                .count()
        })
        .unwrap_or(0)
}

/// Total memory kB from /proc/meminfo MemTotal.
pub fn mem_total_kb(proc_root: &Path) -> u64 {
    std::fs::read_to_string(proc_root.join("meminfo"))
        .ok()
        .and_then(|t| {
            t.lines()
                .find(|l| l.starts_with("MemTotal:"))
                .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
        })
        .unwrap_or(0)
}

/// Full inventory.
pub fn inventory(sys_root: &Path, proc_root: &Path) -> Hardware {
    let mut h = dmi(sys_root);
    let (model, compat) = device_tree(proc_root);
    h.dt_model = model;
    h.dt_compatible = compat;
    h.cpu_count = cpu_count(proc_root, sys_root);
    h.mem_total_kb = mem_total_kb(proc_root);
    h
}

/// Chassis type name mapping (DMI spec subset).
pub fn chassis_name(code: &str) -> &'static str {
    match code.trim() {
        "1" => "Other",
        "2" => "Unknown",
        "3" => "Desktop",
        "4" => "Low Profile Desktop",
        "5" => "Pizza Box",
        "6" => "Mini Tower",
        "7" => "Tower",
        "8" => "Portable",
        "9" => "Laptop",
        "10" => "Notebook",
        "11" => "Hand Held",
        "12" => "Docking Station",
        "13" => "All in One",
        "14" => "Sub Notebook",
        "15" => "Space-saving",
        "16" => "Lunch Box",
        "17" => "Main Server Chassis",
        "18" => "Expansion Chassis",
        "19" => "SubChassis",
        "20" => "Bus Expansion Chassis",
        "21" => "Peripheral Chassis",
        "22" => "Storage Chassis",
        "23" => "Rack Mount Chassis",
        "24" => "Sealed-case PC",
        "30" => "Tablet",
        "31" => "Convertible",
        "32" => "Detachable",
        "35" => "IoT Gateway",
        "36" => "Embedded PC",
        "37" => "Mini PC",
        "38" => "Stick PC",
        _ => "Unknown",
    }
}

/// Form factor summary.
pub fn form_factor(h: &Hardware) -> &'static str {
    match h.chassis_type.as_deref() {
        Some(c) if ["8", "9", "10", "14", "30", "31", "32"].contains(&c) => "portable",
        Some(c)
            if [
                "3", "4", "5", "6", "7", "13", "15", "16", "17", "23", "24", "36", "37", "38",
            ]
            .contains(&c) =>
        {
            "desktop/server"
        }
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dmi_reads_fixtures() {
        let root = std::env::temp_dir().join(format!("sigmaos-dm-{}", std::process::id()));
        let id = root.join("class/dmi/id");
        std::fs::create_dir_all(&id).unwrap();
        std::fs::write(id.join("sys_vendor"), "TestVendor\n").unwrap();
        std::fs::write(id.join("product_name"), "TestBook\n").unwrap();
        std::fs::write(id.join("chassis_type"), "10\n").unwrap();
        let h = dmi(&root);
        assert_eq!(h.sys_vendor.as_deref(), Some("TestVendor"));
        assert_eq!(h.product_name.as_deref(), Some("TestBook"));
        assert_eq!(h.chassis_type.as_deref(), Some("10"));
        assert_eq!(form_factor(&h), "portable");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn device_tree_parse() {
        let root = std::env::temp_dir().join(format!("sigmaos-dt-{}", std::process::id()));
        let dt = root.join("device-tree");
        std::fs::create_dir_all(&dt).unwrap();
        std::fs::write(dt.join("model"), b"TestMachine\0").unwrap();
        std::fs::write(dt.join("compatible"), b"test,v1\0test,v2\0").unwrap();
        let (m, c) = device_tree(&root);
        assert_eq!(m.as_deref(), Some("TestMachine"));
        assert_eq!(c, vec!["test,v1", "test,v2"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn mem_total_parse() {
        let root = std::env::temp_dir().join(format!("sigmaos-mem-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("meminfo"),
            "MemTotal:       16384000 kB\nMemFree:  1000 kB\n",
        )
        .unwrap();
        assert_eq!(mem_total_kb(&root), 16384000);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn chassis_names() {
        assert_eq!(chassis_name("10"), "Notebook");
        assert_eq!(chassis_name("3"), "Desktop");
        assert_eq!(chassis_name("99"), "Unknown");
    }
}
