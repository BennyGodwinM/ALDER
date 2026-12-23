// Temporary: which ways of starting a program on Windows hand it the parent's open sockets?
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::time::Duration;

fn launch(mech: &str, args: &str) {
    let exe = std::env::current_exe().unwrap();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        match mech {
            "direct" => {
                Command::new(&exe).args(args.split(' ')).spawn().unwrap();
            }
            "startb" | "startw" => {
                let b = if mech == "startb" { "/B " } else { "" };
                let mut c = Command::new("cmd");
                c.env("P", &exe);
                c.raw_arg(format!(r#"/d /v:off /c start "" {b}"%P%" {args}"#));
                c.creation_flags(0x0800_0000);
                c.spawn().unwrap();
            }
            "ps" => {
                let mut c = Command::new("powershell");
                c.env("P", &exe);
                c.args(["-NoProfile", "-NonInteractive", "-Command"]);
                c.arg(format!("Start-Process -FilePath $env:P -ArgumentList '{args}' -WindowStyle Hidden"));
                c.creation_flags(0x0800_0000);
                c.status().unwrap();
            }
            _ => panic!("{mech}"),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = mech;
        Command::new(&exe).args(args.split(' ')).spawn().unwrap();
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a[0].as_str() {
        "run" => {
            for first in ["direct", "startb", "startw"] {
                for second in ["none", "direct", "startb", "startw", "ps"] {
                    let port_file = std::env::temp_dir().join(format!("probe-{first}-{second}"));
                    let _ = std::fs::remove_file(&port_file);
                    let exe = std::env::current_exe().unwrap();
                    let mut server = Command::new(&exe)
                        .args(["server", first, second, port_file.to_str().unwrap()])
                        .spawn()
                        .unwrap();
                    let port: u16 = loop {
                        std::thread::sleep(Duration::from_millis(50));
                        if let Ok(p) = std::fs::read_to_string(&port_file).unwrap_or_default().trim().parse() {
                            break p;
                        }
                    };
                    let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
                    server.wait().unwrap();
                    std::thread::sleep(Duration::from_secs(6));
                    c.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                    let mut b = [0u8; 8];
                    let held = matches!(c.read(&mut b), Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock));
                    println!("first={first:7} second={second:7} connection {}", if held { "HELD" } else { "closed" });
                    std::io::stdout().flush().unwrap();
                    let _ = Command::new("taskkill").args(["/F", "/IM", "grand.exe"]).output();
                    std::thread::sleep(Duration::from_secs(14));
                }
            }
        }
        "server" => {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            std::fs::write(&a[3], l.local_addr().unwrap().port().to_string()).unwrap();
            let (_c, _) = l.accept().unwrap();
            launch(&a[1], &format!("child {}", a[2]));
            std::thread::sleep(Duration::from_millis(400));
            std::process::exit(0);
        }
        "child" => {
            if a[1] == "none" {
                std::thread::sleep(Duration::from_secs(18));
            } else {
                launch(&a[1], "sleep");
            }
        }
        "sleep" => std::thread::sleep(Duration::from_secs(12)),
        _ => {}
    }
}
