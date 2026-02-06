use clap::Parser;
use netstat2::{AddressFamilyFlags, ProtocolFlags, ProtocolSocketInfo, get_sockets_info};
use std::io::{self, Write};

#[cfg(unix)]
use nix::sys::signal::{kill, Signal};
#[cfg(unix)]
use nix::unistd::Pid;

/// Kill processes listening on a specific port or by PID
///
/// kill-x is a utility to terminate processes that are listening on a specified port
/// or directly by process ID. It searches for TCP connections and sends signals to
/// terminate the associated processes.
#[derive(Parser, Debug)]
#[command(name = "kill-x")]
#[command(author = "Ramkumar kushwah <kushwahramkumar@gmail.com>")]
#[command(version = "1.0")]
#[command(about = "Kill processes listening on a specific port or by PID", long_about = None)]
struct Args {
    /// Port number to target (e.g., 8080, 3000)
    #[arg(short, long, value_name = "PORT", conflicts_with = "pid")]
    port: Option<u16>,

    /// Process ID to kill directly
    #[arg(long, value_name = "PID", conflicts_with = "port")]
    pid: Option<u32>,

    /// Use SIGKILL instead of SIGTERM (force kill)
    #[arg(short, long)]
    force: bool,

    /// Dry run - show what would be killed without actually killing
    #[arg(short = 'n', long)]
    dry_run: bool,

    /// Skip confirmation prompt (auto-confirm)
    #[arg(short = 'y', long)]
    yes: bool,

    /// Show process names if available
    #[arg(short = 'v', long)]
    verbose: bool,

    /// List all processes on the port without killing
    #[arg(short, long)]
    list: bool,
}

#[cfg(unix)]
fn get_process_name(pid: u32) -> Option<String> {
    use std::fs;
    
    let cmdline_path = format!("/proc/{}/cmdline", pid);
    fs::read_to_string(&cmdline_path)
        .ok()
        .and_then(|content| {
            let name = content
                .split('\0')
                .next()
                .unwrap_or("")
                .split('/')
                .last()
                .unwrap_or("")
                .to_string();
            if name.is_empty() {
                None
            } else {
                Some(name)
            }
        })
        .or_else(|| {
            let comm_path = format!("/proc/{}/comm", pid);
            fs::read_to_string(&comm_path)
                .ok()
                .map(|s| s.trim().to_string())
        })
}

#[cfg(not(unix))]
fn get_process_name(_pid: u32) -> Option<String> {
    None
}

fn ask_confirmation(message: &str) -> bool {
    print!("{} (y/N): ", message);
    io::stdout().flush().unwrap();
    
    let mut input = String::new();
    io::stdin().read_line(&mut input).unwrap();
    
    matches!(input.trim().to_lowercase().as_str(), "y" | "yes")
}

fn is_system_port(port: u16) -> bool {
    port < 1024
}

fn is_common_service_port(port: u16) -> bool {
    matches!(port, 
        22 | 80 | 443 | 3306 | 5432 | 6379 | 27017 | 5000 | 8000 | 8080 | 9000
    )
}

#[cfg(unix)]
fn kill_process(pid: u32, force: bool, process_name: Option<&str>) -> Result<(), String> {
    let signal = if force {
        Signal::SIGKILL
    } else {
        Signal::SIGTERM
    };
    
    let name_display = process_name
        .map(|n| format!(" ({})", n))
        .unwrap_or_default();
    
    match kill(Pid::from_raw(pid as i32), signal) {
        Ok(_) => {
            println!("✓ Successfully sent {:?} to PID {}{}", signal, pid, name_display);
            Ok(())
        }
        Err(e) => {
            let error_msg = format!("✗ Failed to kill PID {}{}: {}", pid, name_display, e);
            eprintln!("{}", error_msg);
            Err(error_msg)
        }
    }
}

#[cfg(not(unix))]
fn kill_process(_pid: u32, _force: bool, _process_name: Option<&str>) -> Result<(), String> {
    Err("Killing processes is only supported on Unix systems".to_string())
}

fn main() {
    let args = Args::parse();

    // Validate that either port or pid is provided
    if args.port.is_none() && args.pid.is_none() {
        eprintln!("Error: Either --port or --pid must be specified");
        eprintln!("Use --help for more information");
        std::process::exit(1);
    }

    // Handle direct PID killing
    if let Some(target_pid) = args.pid {
        handle_pid_kill(target_pid, &args);
        return;
    }

    // Handle port-based killing
    if let Some(target_port) = args.port {
        handle_port_kill(target_port, &args);
    }
}

fn handle_pid_kill(target_pid: u32, args: &Args) {
    let process_name = if args.verbose {
        get_process_name(target_pid)
    } else {
        None
    };

    let name_display = process_name.as_deref()
        .map(|n| format!(" ({})", n))
        .unwrap_or_default();

    if args.list {
        println!("Process PID {}{}", target_pid, name_display);
        return;
    }

    if args.dry_run {
        println!("Would kill PID {}{}", target_pid, name_display);
        return;
    }

    // Warning for system processes
    if target_pid < 100 {
        println!("⚠️  WARNING: PID {} appears to be a system process!", target_pid);
        if !args.yes && !ask_confirmation("Are you sure you want to kill this process?") {
            println!("Aborted.");
            return;
        }
    } else if !args.yes {
        if !ask_confirmation(&format!("Kill PID {}{}?", target_pid, name_display)) {
            println!("Aborted.");
            return;
        }
    }

    #[cfg(unix)]
    {
        let _ = kill_process(target_pid, args.force, process_name.as_deref());
    }

    #[cfg(not(unix))]
    {
        eprintln!("Killing processes is only supported on Unix systems");
    }
}

fn handle_port_kill(target_port: u16, args: &Args) {
    // Show warnings for system/common ports
    if is_system_port(target_port) {
        println!("⚠️  WARNING: Port {} is a system/privileged port (< 1024)!", target_port);
    }
    
    if is_common_service_port(target_port) {
        println!("⚠️  WARNING: Port {} is commonly used by system services!", target_port);
        let service_hint = match target_port {
            22 => "SSH",
            80 => "HTTP",
            443 => "HTTPS",
            3306 => "MySQL",
            5432 => "PostgreSQL",
            6379 => "Redis",
            27017 => "MongoDB",
            _ => "a common service",
        };
        println!("   This is typically used by: {}", service_hint);
    }

    let sockets = match get_sockets_info(
        AddressFamilyFlags::IPV4 | AddressFamilyFlags::IPV6,
        ProtocolFlags::TCP,
    ) {
        Ok(sockets) => sockets,
        Err(e) => {
            eprintln!("Error: Failed to read sockets: {}", e);
            std::process::exit(1);
        }
    };

    let mut processes_to_kill = Vec::new();

    for socket in sockets {
        if let ProtocolSocketInfo::Tcp(tcp) = socket.protocol_socket_info {
            if tcp.local_port == target_port {
                for pid in socket.associated_pids {
                    let process_name = if args.verbose {
                        get_process_name(pid)
                    } else {
                        None
                    };
                    processes_to_kill.push((pid, process_name));
                }
            }
        }
    }

    if processes_to_kill.is_empty() {
        println!("No processes found listening on port {}", target_port);
        return;
    }

    // Display found processes
    println!("Found {} process(es) on port {}:", processes_to_kill.len(), target_port);
    for (pid, name) in &processes_to_kill {
        let name_display = name.as_deref()
            .map(|n| format!(" - {}", n))
            .unwrap_or_default();
        println!("  PID: {}{}", pid, name_display);
    }

    if args.list {
        return;
    }

    if args.dry_run {
        println!("\nDry run - would kill {} process(es)", processes_to_kill.len());
        return;
    }

    // Ask for confirmation unless -y flag is set
    if !args.yes {
        let signal_type = if args.force { "SIGKILL (force)" } else { "SIGTERM" };
        let message = format!(
            "\nKill {} process(es) with {}?",
            processes_to_kill.len(),
            signal_type
        );
        
        if !ask_confirmation(&message) {
            println!("Aborted.");
            return;
        }
    }

    // Kill processes
    println!();
    let mut success_count = 0;
    let mut error_count = 0;

    for (pid, name) in processes_to_kill {
        match kill_process(pid, args.force, name.as_deref()) {
            Ok(_) => success_count += 1,
            Err(_) => error_count += 1,
        }
    }

    // Summary
    println!("\nSummary:");
    println!("  Successfully killed: {}", success_count);
    if error_count > 0 {
        println!("  Failed: {}", error_count);
    }

    if error_count > 0 {
        std::process::exit(1);
    }
}