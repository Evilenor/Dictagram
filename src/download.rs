//! Downloads the official model files (pinned commit) with resume, checks each against its git
//! object id, and unzips it. Uses the Windows HTTP stack, so the system proxy is honoured.
use std::io::Write;
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA1_ALG_HANDLE, BCryptHash};

use crate::sys::wide;

const HOST: &str = "raw.githubusercontent.com";
const ROOT: &str = "/dkaraush/tinyasr/39021c5372df3d311c9968583c60331e03ab097b/models/";

/// (file, size of the .gz, git blob id of the .gz)
pub type Pack = (&'static str, u32, &'static str);

/// Needed by every language: speech detection and language identification.
pub const BASE: [Pack; 3] = [
    ("silero_vad.onnx", 1936861, "a7c248644718ed29544de783889463a292995045"),
    ("tinylid.bin", 3878012, "80dfd7679551ab9c2e8e4319e77810aeadea3dd8"),
    ("tinypar.tpar", 714848, "32979b5bb15f2d83da7d5de3a78cd2c402d41011"),
];

/// The languages people here ask for first, then the rest.
pub const PACKS: [Pack; 38] = [
    ("en-fa.tzf", 30111631, "7e05ada18689b74815f301c02157c898bbd855a5"),
    ("en-ru-uk.tzf", 33400935, "b3c9fc7d8f0270eaeae847dfb85d43e81450308f"),
    ("tr-az.tzf", 31313514, "1aaa2c366bd33dc6d269f126d5704a2b4aecc2c7"),
    ("fa.tzf", 35815700, "548616f1c77cf1bc24e23b851b1d4f83310f2871"),
    ("ar.tzf", 31288207, "e5b5af55e1ffcb6a8810ac80c3f84070c519e02d"),
    ("fr-de.tzf", 32274593, "12ade73014b8d33d2b7b12fa23b8e8fd5e9180e0"),
    ("en-es-it-pt.tzf", 32201841, "fa7fd4dd5521159511303a93b307cef17dfbd7b7"),
    ("zh.tzf", 37248441, "ba43ae0609a817720c61a403bf7f7dd3039740b4"),
    ("ja.tzf", 38764152, "72c82e4d2acc91d8a00adabec8f50d2e7c1266e4"),
    ("ko.tzf", 37771646, "f9bdfb76ffc02fc10a2ae16b1b759f62f5679b08"),
    ("hi-mr-ur.tzf", 31845599, "27176a4e7ca0cb5f1b4fe709a5c60c257c372aeb"),
    ("am.tzf", 36730123, "16a7dd25be899759c681947841406842d7687f32"),
    ("be.tzf", 36771925, "4511fad2161cfce94c09f848f9a7ce9930f0c2af"),
    ("bg-sr-hr-bs-sl-mk.tzf", 36792926, "b9ac452fb4267758da0232cb4420d6fa2fa7e804"),
    ("bn.tzf", 35834382, "ee34ebaeaf5d2688142e9a1fb9daab21744f19a0"),
    ("el.tzf", 35845004, "5818dac493899ecc51719473660717419e3ff072"),
    ("en-km.tzf", 30127841, "d27d2c9df9ecf6fdb60a7a4f5a08e22a402c2264"),
    ("gu-bn-pa-si-or-as.tzf", 38290793, "55dd275c1bdfaf5ed1d01f5681bac8d145a0c1f2"),
    ("he.tzf", 37799563, "31950e1a4d12af7f8964f91aefaf7d0b8449eb45"),
    ("hu-fi-et.tzf", 37774766, "06470ed242f8447ce4fbd9ff5474ab6a1bc18161"),
    ("id-ms.tzf", 31307751, "e62b09365ba24bfeb475a8704dd6c37104669bf6"),
    ("ka-hy.tzf", 36813389, "912d07579523bce90740b97f6c34507873ecd3dd"),
    ("kk-ky.tzf", 37766871, "2c7ee4f5d434a94861f4b47bc2fa406a59605ee1"),
    ("ku.tzf", 36787172, "de6b8d4792a4e1aaaba0ccf8cc228ff0fa72f65a"),
    ("lt-lv.tzf", 36807639, "86b59bf69fd4cba0d93dbf651f8c6f20320f57d8"),
    ("mn.tzf", 36715471, "a41a44c3da359041fa0ba9e0a9220cd4bd11a799"),
    ("my.tzf", 35838550, "43675ed1906ef782fd3e6638925d9512b7a50d9a"),
    ("nl-sv-no-da-is-af.tzf", 38278216, "3899856af968762647f00c6d296a93497e87b93b"),
    ("pl-cs-sk.tzf", 31813790, "793fdfaa21522e330f0e2d62b8bd8154be4d40df"),
    ("ro-sq.tzf", 36809390, "46092b338d97dc2892daa5025f33ea5ce5cccf6c"),
    ("ta-te-kn-ml.tzf", 38749394, "023013fca051f4992c716fc187a42eb3ffd15deb"),
    ("tg.tzf", 36742404, "4890e8659d226ac50c34392eb592f522c1387aa7"),
    ("th-lo.tzf", 36804890, "63c26a1290c918b402e7cb198f3a9e934bc73ff5"),
    ("tk.tzf", 36778359, "4747052681da3087fc354083ac8924fad98e2e24"),
    ("tt-ba.tzf", 37754690, "a1416247f9cfb009222f5ae4fe6ee2463b132fdb"),
    ("uz.tzf", 34192850, "c401f86636f691edb358866ac1deafed68cc812f"),
    ("vi.tzf", 36794081, "eeb9ddeb0ea627bf6e808eb1381d3c5a2d6fd790"),
    ("yue.tzf", 39728127, "072482a3ba57013df0d1028769ff7af8dfa1e42d"),
];

struct Handle(*mut core::ffi::c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn handle(h: *mut core::ffi::c_void) -> Result<Handle, String> {
    if h.is_null() { Err(format!("network error: {}", std::io::Error::last_os_error())) } else { Ok(Handle(h)) }
}

/// Appends what the server still has to `part`.
fn pull(name: &str, size: u32, part: &Path, progress: &dyn Fn(u32)) -> Result<(), String> {
    let have = std::fs::metadata(part).map_or(0, |m| m.len());
    let fail = || format!("network error: {}", std::io::Error::last_os_error());
    unsafe {
        let session = handle(WinHttpOpen(wide("Dictagram").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, 20_000, 20_000, 30_000, 30_000);
        let connect = handle(WinHttpConnect(session.0, wide(HOST).as_ptr(), 443, 0))?;
        let path = wide(&format!("{ROOT}{name}.gz"));
        let request = handle(WinHttpOpenRequest(connect.0, wide("GET").as_ptr(), path.as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE))?;
        let range = wide(&format!("Range: bytes={have}-"));
        let (headers, len) = if have > 0 { (range.as_ptr(), (range.len() - 1) as u32) } else { (null(), 0) };
        if WinHttpSendRequest(request.0, headers, len, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(request.0, null_mut()) == 0 {
            return Err(fail());
        }
        let (mut status, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), (&mut status as *mut u32).cast(), &mut n, null_mut());
        let mut done = match status {
            206 => have,
            200 => 0,
            s => return Err(format!("server answered {s}")),
        };
        let mut file = std::fs::OpenOptions::new().create(true).write(true).append(done > 0).truncate(done == 0).open(part).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0u32;
            if WinHttpReadData(request.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut read) == 0 {
                return Err(fail());
            }
            if read == 0 {
                return Ok(());
            }
            file.write_all(&buf[..read as usize]).map_err(|e| e.to_string())?;
            done += read as u64;
            progress((done * 100 / size as u64).min(99) as u32);
        }
    }
}

fn blob_id(data: &[u8]) -> String {
    let mut all = format!("blob {}\0", data.len()).into_bytes();
    all.extend_from_slice(data);
    let mut out = [0u8; 20];
    unsafe { BCryptHash(BCRYPT_SHA1_ALG_HANDLE, null(), 0, all.as_ptr(), all.len() as u32, out.as_mut_ptr(), 20) };
    out.iter().map(|b| format!("{b:02x}")).collect()
}

/// The deflate stream inside a gzip file.
fn gunzip(d: &[u8]) -> Result<Vec<u8>, String> {
    let bad = || "damaged download".to_string();
    if d.len() < 18 || d[0..3] != [0x1f, 0x8b, 8] {
        return Err(bad());
    }
    let (flags, mut at) = (d[3], 10);
    if flags & 4 != 0 {
        at += 2 + u16::from_le_bytes([d[10], d[11]]) as usize;
    }
    for bit in [8, 16] {
        if flags & bit != 0 {
            at += d.get(at..).and_then(|r| r.iter().position(|&b| b == 0)).ok_or_else(bad)? + 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    miniz_oxide::inflate::decompress_to_vec(d.get(at..d.len() - 8).ok_or_else(bad)?).map_err(|_| bad())
}

pub fn fetch(dir: &Path, pack: Pack, progress: &dyn Fn(u32)) -> Result<(), String> {
    let (name, size, id) = pack;
    if dir.join(name).exists() {
        return Ok(());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let part = dir.join(format!("{name}.gz.part"));
    let length = || std::fs::metadata(&part).map_or(0, |m| m.len());
    let mut stalls = 0;
    while length() < size as u64 {
        let before = length();
        let result = pull(name, size, &part, progress);
        // a server that keeps answering without sending anything must not loop for ever
        stalls = if length() > before { 0 } else { stalls + 1 };
        if stalls >= 5 {
            return Err(result.err().unwrap_or_else(|| "the download stopped".into()));
        }
        if result.is_err() {
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    }
    let data = std::fs::read(&part).map_err(|e| e.to_string())?;
    if blob_id(&data) != id {
        let _ = std::fs::remove_file(&part);
        return Err("checksum does not match, try again".into());
    }
    std::fs::write(dir.join(name), gunzip(&data)?).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&part);
    Ok(())
}
