//! Try to open a raw Bluetooth L2CAP socket to the controller.
//! If successful, we can bypass xinputhid and send Joy-Con commands directly.
//!
//! BT HID uses two L2CAP channels:
//!   PSM 0x0011 = HID Control (for SET_REPORT, GET_REPORT)
//!   PSM 0x0013 = HID Interrupt (for INPUT/OUTPUT reports)

use std::mem;

use windows::Win32::Networking::WinSock::*;

// Windows Bluetooth socket constants
const AF_BTH: i32 = 32;
const BTHPROTO_L2CAP: i32 = 0x0100;

const PSM_HID_CONTROL: u16 = 0x0011;
const PSM_HID_INTERRUPT: u16 = 0x0013;

// Controller BT MAC addresses (from our scans)
const MAC_CONTROLLER_1: u64 = 0xA05A5F08434E;
const MAC_CONTROLLER_2: u64 = 0xA05A5F08276B;

#[repr(C)]
#[allow(non_snake_case)]
struct SOCKADDR_BTH {
    addressFamily: u16,
    btAddr: u64,
    serviceClassId: [u8; 16],
    port: u32,
}

fn try_connect(name: &str, mac: u64, psm: u16, psm_name: &str) {
    // Create L2CAP socket
    let sock = match unsafe { socket(AF_BTH, WINSOCK_SOCKET_TYPE(1), BTHPROTO_L2CAP) } {
        Ok(s) => s,
        Err(e) => {
            println!("  [FAIL] socket creation failed: {}", e);
            return;
        }
    };

    let addr = SOCKADDR_BTH {
        addressFamily: AF_BTH as u16,
        btAddr: mac,
        serviceClassId: [0u8; 16],
        port: psm as u32,
    };

    // Set connection timeout (5 seconds)
    let timeout: i32 = 5000;
    unsafe {
        let _ = setsockopt(
            sock,
            SOL_SOCKET as i32,
            SO_RCVTIMEO as i32,
            Some(&timeout.to_le_bytes()),
        );
        let _ = setsockopt(
            sock,
            SOL_SOCKET as i32,
            SO_SNDTIMEO as i32,
            Some(&timeout.to_le_bytes()),
        );
    }

    let result = unsafe {
        connect(
            sock,
            &addr as *const SOCKADDR_BTH as *const SOCKADDR,
            mem::size_of::<SOCKADDR_BTH>() as i32,
        )
    };

    if result == 0 {
        println!("  [!!!] {} CONNECTED to {} PSM {} !!!", name, psm_name, psm);

        // Try to send Joy-Con "Request Device Info" (subcmd 0x02)
        let mut joycon_cmd = [0u8; 49];
        // For BT HID, L2CAP interrupt channel data starts with transaction header
        // 0xA2 = DATA | OUTPUT on HID Interrupt channel
        joycon_cmd[0] = 0xA2;
        joycon_cmd[1] = 0x01; // Report ID: Rumble + Subcmd
        joycon_cmd[2] = 0x00; // Timer/counter
        // Neutral rumble bytes
        joycon_cmd[3] = 0x00;
        joycon_cmd[4] = 0x01;
        joycon_cmd[5] = 0x40;
        joycon_cmd[6] = 0x40;
        joycon_cmd[7] = 0x00;
        joycon_cmd[8] = 0x01;
        joycon_cmd[9] = 0x40;
        joycon_cmd[10] = 0x40;
        joycon_cmd[11] = 0x02; // Subcmd 0x02 = Request Device Info

        let sent = unsafe { send(sock, &joycon_cmd, SEND_RECV_FLAGS(0)) };
        println!("    Sent: {} bytes", sent);

        // Now try subcmd 0x03 = Set input report mode to 0x30 (Standard full)
        let mut mode_cmd = [0u8; 49];
        mode_cmd[0] = 0xA2;
        mode_cmd[1] = 0x01;
        mode_cmd[2] = 0x01; // Timer
        mode_cmd[3] = 0x00; mode_cmd[4] = 0x01; mode_cmd[5] = 0x40; mode_cmd[6] = 0x40;
        mode_cmd[7] = 0x00; mode_cmd[8] = 0x01; mode_cmd[9] = 0x40; mode_cmd[10] = 0x40;
        mode_cmd[11] = 0x03; // Subcmd 0x03 = Set input report mode
        mode_cmd[12] = 0x30; // 0x30 = Standard full mode (6-axis + buttons + sticks + triggers)

        let sent2 = unsafe { send(sock, &mode_cmd, SEND_RECV_FLAGS(0)) };
        println!("    Sent mode switch: {} bytes", sent2);

        // Try to read response
        let mut recv_buf = [0u8; 512];
        for attempt in 0..5 {
            let received = unsafe { recv(sock, &mut recv_buf, SEND_RECV_FLAGS(0)) };
            if received > 0 {
                print!("    Recv[{}] {} bytes: ", attempt, received);
                let len = std::cmp::min(received as usize, 64);
                for b in &recv_buf[..len] {
                    print!("{:02X} ", b);
                }
                if received as usize > 64 {
                    print!("...");
                }
                println!();
            } else {
                let err = unsafe { WSAGetLastError() };
                println!("    Recv[{}] failed: WSA error {}", attempt, err.0);
                break;
            }
        }

        unsafe { let _ = closesocket(sock); }
    } else {
        let err = unsafe { WSAGetLastError() };
        println!("  [FAIL] {} connect to {} failed: WSA error {} ({})",
            name, psm_name, err.0, wsa_error_name(err.0));
        unsafe { let _ = closesocket(sock); }
    }
}

fn wsa_error_name(code: i32) -> &'static str {
    match code {
        10004 => "WSAEINTR",
        10013 => "WSAEACCES",
        10014 => "WSAEFAULT",
        10022 => "WSAEINVAL",
        10024 => "WSAEMFILE",
        10035 => "WSAEWOULDBLOCK",
        10036 => "WSAEINPROGRESS",
        10037 => "WSAEALREADY",
        10038 => "WSAENOTSOCK",
        10039 => "WSAEDESTADDRREQ",
        10040 => "WSAEMSGSIZE",
        10041 => "WSAEPROTOTYPE",
        10042 => "WSAENOPROTOOPT",
        10043 => "WSAEPROTONOSUPPORT",
        10044 => "WSAESOCKTNOSUPPORT",
        10045 => "WSAEOPNOTSUPP",
        10046 => "WSAEPFNOSUPPORT",
        10047 => "WSAEAFNOSUPPORT",
        10048 => "WSAEADDRINUSE",
        10049 => "WSAEADDRNOTAVAIL",
        10050 => "WSAENETDOWN",
        10051 => "WSAENETUNREACH",
        10052 => "WSAENETRESET",
        10053 => "WSAECONNABORTED",
        10054 => "WSAECONNRESET",
        10055 => "WSAENOBUFS",
        10056 => "WSAEISCONN",
        10057 => "WSAENOTCONN",
        10058 => "WSAESHUTDOWN",
        10060 => "WSAETIMEDOUT",
        10061 => "WSAECONNREFUSED",
        10064 => "WSAEHOSTDOWN",
        10065 => "WSAEHOSTUNREACH",
        _ => "UNKNOWN",
    }
}

fn main() {
    println!("=== BT L2CAP Direct Probe ===");
    println!("Attempting to bypass xinputhid via raw BT sockets\n");

    // Initialize Winsock
    unsafe {
        let mut wsa_data: WSADATA = mem::zeroed();
        let result = WSAStartup(0x0202, &mut wsa_data);
        if result != 0 {
            eprintln!("WSAStartup failed: {}", result);
            return;
        }
        println!("[OK] Winsock initialized (version {}.{})\n",
            wsa_data.wVersion & 0xFF, wsa_data.wVersion >> 8);
    }

    let controllers = [
        ("Controller_1 (434E)", MAC_CONTROLLER_1),
        ("Controller_2 (276B)", MAC_CONTROLLER_2),
    ];

    let psms = [
        ("HID_Control", PSM_HID_CONTROL),
        ("HID_Interrupt", PSM_HID_INTERRUPT),
        ("SDP", 0x0001),
    ];

    for (ctrl_name, mac) in &controllers {
        println!("--- {} (MAC: {:012X}) ---", ctrl_name, mac);
        for (psm_name, psm) in &psms {
            try_connect(ctrl_name, *mac, *psm, psm_name);
        }
        println!();
    }

    // Also try SOCK_SEQPACKET (type 5) which some L2CAP implementations prefer
    println!("--- Trying SOCK_SEQPACKET ---");
    for (ctrl_name, mac) in &controllers {
        let sock = match unsafe { socket(AF_BTH, WINSOCK_SOCKET_TYPE(5), BTHPROTO_L2CAP) } {
            Ok(s) => {
                println!("  [OK] {} SEQPACKET socket created", ctrl_name);
                s
            }
            Err(e) => {
                println!("  [FAIL] {} SEQPACKET socket: {}", ctrl_name, e);
                continue;
            }
        };

        let addr = SOCKADDR_BTH {
            addressFamily: AF_BTH as u16,
            btAddr: *mac,
            serviceClassId: [0u8; 16],
            port: PSM_HID_INTERRUPT as u32,
        };

        let result = unsafe {
            connect(
                sock,
                &addr as *const SOCKADDR_BTH as *const SOCKADDR,
                mem::size_of::<SOCKADDR_BTH>() as i32,
            )
        };

        if result == 0 {
            println!("  [!!!] {} SEQPACKET CONNECTED!", ctrl_name);
        } else {
            let err = unsafe { WSAGetLastError() };
            println!("  [FAIL] {} SEQPACKET connect: WSA {} ({})", ctrl_name, err.0, wsa_error_name(err.0));
        }
        unsafe { let _ = closesocket(sock); }
    }

    // Cleanup
    unsafe { WSACleanup(); }
    println!("\n=== Done ===");

    // Keep window open
    println!("\nPress Enter to exit...");
    let mut buf = String::new();
    let _ = std::io::stdin().read_line(&mut buf);
}
