// Tauri IPC hooks for the adapter's tests, which import Tauri only through here.
export { invoke } from "@tauri-apps/api/core";
export { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
