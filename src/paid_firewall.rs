//! Removal-only support for the WFP sublayer installed by old PAID builds.
//! No new filter or sublayer can be created through this module.

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{FWP_E_SUBLAYER_NOT_FOUND, HANDLE};
use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform::*;
use windows_sys::Win32::System::Rpc::RPC_C_AUTHN_WINNT;

const RETIRED_SUBLAYER: GUID = GUID::from_u128(0xb6a70f2c_6585_47d5_96cd_eae6d3941303);

fn check(status: u32, operation: &str) -> Result<(), String> {
    if status == 0 {
        Ok(())
    } else {
        Err(format!(
            "Retired WFP routing cleanup — {operation}: 0x{status:08X}"
        ))
    }
}

struct Engine {
    handle: HANDLE,
    sublayer: GUID,
}

impl Engine {
    fn open(sublayer: GUID) -> Result<Self, String> {
        let mut handle = null_mut();
        let session = FWPM_SESSION0 {
            flags: 0,
            txnWaitTimeoutInMSec: 5_000,
            ..Default::default()
        };
        check(
            unsafe { FwpmEngineOpen0(null(), RPC_C_AUTHN_WINNT, null(), &session, &mut handle) },
            "FwpmEngineOpen0",
        )?;
        Ok(Self { handle, sublayer })
    }

    fn transaction(&self, work: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        check(
            unsafe { FwpmTransactionBegin0(self.handle, 0) },
            "FwpmTransactionBegin0",
        )?;
        let result = work().and_then(|()| {
            check(
                unsafe { FwpmTransactionCommit0(self.handle) },
                "FwpmTransactionCommit0",
            )
        });
        if result.is_err() {
            unsafe { FwpmTransactionAbort0(self.handle) };
        }
        result
    }

    fn remove_sublayer(&self) -> Result<(), String> {
        self.transaction(|| {
            self.clear_filters()?;
            let status = unsafe { FwpmSubLayerDeleteByKey0(self.handle, &self.sublayer) };
            if status == FWP_E_SUBLAYER_NOT_FOUND as u32 {
                return Ok(());
            }
            check(status, "FwpmSubLayerDeleteByKey0")
        })
    }

    fn clear_filters(&self) -> Result<(), String> {
        let mut enumeration = null_mut();
        check(
            unsafe { FwpmFilterCreateEnumHandle0(self.handle, null(), &mut enumeration) },
            "FwpmFilterCreateEnumHandle0",
        )?;
        let result = self.owned_filter_keys(enumeration);
        let close = check(
            unsafe { FwpmFilterDestroyEnumHandle0(self.handle, enumeration) },
            "FwpmFilterDestroyEnumHandle0",
        );
        for key in result? {
            check(
                unsafe { FwpmFilterDeleteByKey0(self.handle, &key) },
                "FwpmFilterDeleteByKey0",
            )?;
        }
        close
    }

    fn owned_filter_keys(&self, enumeration: HANDLE) -> Result<Vec<GUID>, String> {
        let mut keys = Vec::new();
        loop {
            let mut entries = null_mut();
            let mut count = 0;
            check(
                unsafe { FwpmFilterEnum0(self.handle, enumeration, 128, &mut entries, &mut count) },
                "FwpmFilterEnum0",
            )?;
            for index in 0..count {
                let entry = unsafe { &**entries.add(index as usize) };
                let key = entry.subLayerKey;
                if key.data1 == self.sublayer.data1
                    && key.data2 == self.sublayer.data2
                    && key.data3 == self.sublayer.data3
                    && key.data4 == self.sublayer.data4
                {
                    keys.push(entry.filterKey);
                }
            }
            free(entries);
            if count < 128 {
                return Ok(keys);
            }
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        unsafe { FwpmEngineClose0(self.handle) };
    }
}

fn free<T>(data: *mut T) {
    if !data.is_null() {
        let mut memory: *mut c_void = data.cast();
        unsafe { FwpmFreeMemory0(&mut memory) };
    }
}

pub(super) fn remove() -> Result<(), String> {
    Engine::open(RETIRED_SUBLAYER)?.remove_sublayer()
}
