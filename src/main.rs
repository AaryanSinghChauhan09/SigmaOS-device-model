#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-hwmodel — hardware inventory CLI.
//!
//! Usage: sigmaos-hwmodel [json]
//! Env SIGMAOS_SYS, SIGMAOS_PROC override roots.

use device_model as lib;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1] != "json" {
        eprintln!("usage: sigmaos-hwmodel [json]");
        return ExitCode::from(2);
    }
    let sys =
        std::path::PathBuf::from(std::env::var("SIGMAOS_SYS").unwrap_or_else(|_| "/sys".into()));
    let proc =
        std::path::PathBuf::from(std::env::var("SIGMAOS_PROC").unwrap_or_else(|_| "/proc".into()));
    let h = lib::inventory(&sys, &proc);
    if args.get(1).map(String::as_str) == Some("json") {
        println!("{{");
        println!("  \"sys_vendor\": {:?},", h.sys_vendor);
        println!("  \"product_name\": {:?},", h.product_name);
        println!("  \"product_version\": {:?},", h.product_version);
        println!("  \"board_name\": {:?},", h.board_name);
        println!("  \"bios_vendor\": {:?},", h.bios_vendor);
        println!("  \"bios_version\": {:?},", h.bios_version);
        println!("  \"bios_date\": {:?},", h.bios_date);
        println!("  \"chassis_type\": {:?},", h.chassis_type);
        println!("  \"product_uuid\": {:?},", h.product_uuid);
        println!("  \"dt_model\": {:?},", h.dt_model);
        println!("  \"dt_compatible\": {:?},", h.dt_compatible);
        println!("  \"cpu_count\": {},", h.cpu_count);
        println!("  \"mem_total_kb\": {}", h.mem_total_kb);
        println!("}}");
    } else {
        println!(
            "system: {} {}",
            h.sys_vendor.as_deref().unwrap_or("-"),
            h.product_name.as_deref().unwrap_or("-")
        );
        println!("board: {}", h.board_name.as_deref().unwrap_or("-"));
        println!(
            "bios: {} {} ({})",
            h.bios_vendor.as_deref().unwrap_or("-"),
            h.bios_version.as_deref().unwrap_or("-"),
            h.bios_date.as_deref().unwrap_or("-")
        );
        if let Some(c) = &h.chassis_type {
            println!("chassis: {} ({})", lib::chassis_name(c), c);
        }
        if let Some(m) = &h.dt_model {
            println!("device-tree: {m}");
        }
        println!(
            "cpus: {} memory: {} kB ({:.1} GiB)",
            h.cpu_count,
            h.mem_total_kb,
            h.mem_total_kb as f64 / 1048576.0
        );
        println!("form factor: {}", lib::form_factor(&h));
    }
    ExitCode::SUCCESS
}
