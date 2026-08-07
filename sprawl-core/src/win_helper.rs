use std::fs;
use std::path::PathBuf;
use windows::Win32::Storage::FileSystem::{CreateFileW, GetFileInformationByHandle, GetFinalPathNameByHandleW, OpenFileById, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_BACKUP_SEMANTICS, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::Ioctl::{READ_USN_JOURNAL_DATA_V1, READ_USN_JOURNAL_DATA_V0, USN_RECORD_V2, USN_REASON_FILE_CREATE, USN_REASON_FILE_DELETE, USN_JOURNAL_DATA_V2, USN_REASON_RENAME_OLD_NAME, USN_REASON_RENAME_NEW_NAME, FSCTL_QUERY_USN_JOURNAL, FSCTL_READ_USN_JOURNAL, USN_RECORD_V3};


use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::Foundation::{GENERIC_READ, HANDLE};

use windows::core::PCWSTR;

const BUF_SIZE: usize = 64*1024;

pub fn get_frn(path: &str) -> Option<u64> {
    let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();

    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            None,
        ).ok()? // access denied, file vanished mid-walk, etc. -> None instead of panic
    };

    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    let result = unsafe {
        let ok = GetFileInformationByHandle(handle, &mut info).is_ok();
        windows::Win32::Foundation::CloseHandle(handle).ok();
        ok
    };

    if !result {
        return None;
    }

    Some(((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64)
}

pub fn get_volume(vol: &str)  -> windows::core::Result<HANDLE>{

    let v: Vec<u16> = vol.encode_utf16().chain(Some(0)).collect();
    unsafe {
        CreateFileW(
            PCWSTR(v.as_ptr()),
            GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    }
}

pub fn query_usn(handle: HANDLE) -> USN_JOURNAL_DATA_V2{

    let mut buffer: USN_JOURNAL_DATA_V2 = Default::default();

    let mut bytes_returned = 0u32;

    unsafe {
        DeviceIoControl(
            handle,
            FSCTL_QUERY_USN_JOURNAL,
            None,
            0,
            Some((&mut buffer as *mut USN_JOURNAL_DATA_V2).cast()),
            size_of::<USN_JOURNAL_DATA_V2>() as u32,
            Some(&mut bytes_returned),
            None,
        ).unwrap()
    }

    buffer
}

pub fn get_usn_record(handle: HANDLE, journal_params: &READ_USN_JOURNAL_DATA_V1 ) -> windows::core::Result<(Vec<u8>, u32)> {

    let mut buffer = vec![0u8; 64 * 1024];
    let mut bytes_returned = 0u32;


    unsafe {
        DeviceIoControl(
            handle,
            FSCTL_READ_USN_JOURNAL,
            Some((journal_params as *const READ_USN_JOURNAL_DATA_V1).cast()),
            size_of::<READ_USN_JOURNAL_DATA_V1>() as u32,
            Some(buffer.as_mut_ptr().cast()),
            buffer.len() as u32,
            Some(&mut bytes_returned),
            None,
        )?;
    }

    Ok((buffer, bytes_returned))
}

pub fn save_usn(curr_usn: i64) {

    fs::write("last_usn.txt", curr_usn.to_string()).unwrap();
}

pub fn read_usn() -> i64{

   
    fs::read_to_string("last_usn.txt").unwrap().parse::<i64>().unwrap()

}

pub fn get_filename(record: &USN_RECORD_V3) ->String {
    unsafe {
        let ptr = (record as *const USN_RECORD_V3 as *const u8)
        .add(record.FileNameOffset as usize)
        as *const u16;

        let slice = std::slice::from_raw_parts(
            ptr,
            record.FileNameLength as usize/2
        );

        String::from_utf16_lossy(slice)
    }
}

pub fn get_parent_frn_from_record(record: &USN_RECORD_V3) -> u64 {
    let parent_frn_slice: [u8; 16] = record.ParentFileReferenceNumber.Identifier.try_into().unwrap();
    let pfrn128: u128 = u128::from_le_bytes(parent_frn_slice);

    pfrn128 as u64
}

pub fn get_frn_from_record(record: &USN_RECORD_V3) -> u64 {
    let frn_slice: [u8; 16] = record.FileReferenceNumber.Identifier.try_into().unwrap();
    let frn128: u128 = u128::from_le_bytes(frn_slice);

    frn128 as u64
}

pub fn query_journal(journal: USN_JOURNAL_DATA_V2, usn: i64) -> READ_USN_JOURNAL_DATA_V1 {
    let read_data = READ_USN_JOURNAL_DATA_V1 {
        StartUsn: usn,
        ReasonMask: u32::MAX,
        ReturnOnlyOnClose: 0,
        Timeout: 5_000_000,
        BytesToWaitFor: 1,
        UsnJournalID: journal.UsnJournalID,
        MinMajorVersion: 2,
        MaxMajorVersion: 3,
    };

    read_data
}



