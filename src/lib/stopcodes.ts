// Blue screens in plain words. The names are Microsoft's, and the rest says what usually helps.
import { lang, t } from './i18n.svelte'

type Cause = 'driver' | 'graphics' | 'memory' | 'hardware' | 'drive' | 'windows' | 'button'

const codes: Record<number, [string, Cause]> = {
  0x0a: ['IRQL_NOT_LESS_OR_EQUAL', 'driver'],
  0x18: ['REFERENCE_BY_POINTER', 'driver'],
  0x19: ['BAD_POOL_HEADER', 'memory'],
  0x1a: ['MEMORY_MANAGEMENT', 'memory'],
  0x1e: ['KMODE_EXCEPTION_NOT_HANDLED', 'driver'],
  0x24: ['NTFS_FILE_SYSTEM', 'drive'],
  0x3b: ['SYSTEM_SERVICE_EXCEPTION', 'driver'],
  0x4e: ['PFN_LIST_CORRUPT', 'memory'],
  0x50: ['PAGE_FAULT_IN_NONPAGED_AREA', 'memory'],
  0x77: ['KERNEL_STACK_INPAGE_ERROR', 'drive'],
  0x7a: ['KERNEL_DATA_INPAGE_ERROR', 'drive'],
  0x7b: ['INACCESSIBLE_BOOT_DEVICE', 'drive'],
  0x7e: ['SYSTEM_THREAD_EXCEPTION_NOT_HANDLED', 'driver'],
  0x7f: ['UNEXPECTED_KERNEL_MODE_TRAP', 'hardware'],
  0x9c: ['MACHINE_CHECK_EXCEPTION', 'hardware'],
  0x9f: ['DRIVER_POWER_STATE_FAILURE', 'driver'],
  0xa0: ['INTERNAL_POWER_ERROR', 'driver'],
  0xbe: ['ATTEMPTED_WRITE_TO_READONLY_MEMORY', 'driver'],
  0xc2: ['BAD_POOL_CALLER', 'driver'],
  0xc4: ['DRIVER_VERIFIER_DETECTED_VIOLATION', 'driver'],
  0xc5: ['DRIVER_CORRUPTED_EXPOOL', 'driver'],
  0xd1: ['DRIVER_IRQL_NOT_LESS_OR_EQUAL', 'driver'],
  0xe2: ['MANUALLY_INITIATED_CRASH', 'button'],
  0xea: ['THREAD_STUCK_IN_DEVICE_DRIVER', 'graphics'],
  0xef: ['CRITICAL_PROCESS_DIED', 'windows'],
  0xf4: ['CRITICAL_OBJECT_TERMINATION', 'windows'],
  0xf7: ['DRIVER_OVERRAN_STACK_BUFFER', 'driver'],
  0xfc: ['ATTEMPTED_EXECUTE_OF_NOEXECUTE_MEMORY', 'driver'],
  0xfe: ['BUGCODE_USB_DRIVER', 'driver'],
  0x101: ['CLOCK_WATCHDOG_TIMEOUT', 'hardware'],
  0x109: ['CRITICAL_STRUCTURE_CORRUPTION', 'memory'],
  0x10d: ['WDF_VIOLATION', 'driver'],
  0x10e: ['VIDEO_MEMORY_MANAGEMENT_INTERNAL', 'graphics'],
  0x113: ['VIDEO_DXGKRNL_FATAL_ERROR', 'graphics'],
  0x116: ['VIDEO_TDR_FAILURE', 'graphics'],
  0x117: ['VIDEO_TDR_TIMEOUT_DETECTED', 'graphics'],
  0x119: ['VIDEO_SCHEDULER_INTERNAL_ERROR', 'graphics'],
  0x124: ['WHEA_UNCORRECTABLE_ERROR', 'hardware'],
  0x12b: ['FAULTY_HARDWARE_CORRUPTED_PAGE', 'hardware'],
  0x133: ['DPC_WATCHDOG_VIOLATION', 'driver'],
  0x139: ['KERNEL_SECURITY_CHECK_FAILURE', 'driver'],
  0x13a: ['KERNEL_MODE_HEAP_CORRUPTION', 'driver'],
  0x144: ['BUGCODE_USB3_DRIVER', 'driver'],
  0x154: ['UNEXPECTED_STORE_EXCEPTION', 'drive'],
  0x157: ['KERNEL_THREAD_PRIORITY_FLOOR_VIOLATION', 'driver'],
  0x18b: ['SECURE_KERNEL_ERROR', 'windows'],
  0x1c8: ['MANUALLY_INITIATED_POWER_BUTTON_HOLD', 'button'],
  0x1ca: ['SYNTHETIC_WATCHDOG_TIMEOUT', 'hardware'],
  0x20001: ['HYPERVISOR_ERROR', 'hardware'],
}

/** The part of Windows or the driver that a crash report names, by how it begins. */
const drivers: [RegExp, string, string][] = [
  [/^nv(?!me)/, 'the NVIDIA graphics driver', 'NVIDIA 그래픽 드라이버'],
  [/^(ati|amdkmdag|amdkmdap)/, 'the AMD graphics driver', 'AMD 그래픽 드라이버'],
  [/^igd/, 'the Intel graphics driver', 'Intel 그래픽 드라이버'],
  [/^(dxgkrnl|dxgmms|watchdog)/, 'the graphics part of Windows, which mostly trips over the graphics driver', 'Windows 그래픽 구성 요소(대개 그래픽 드라이버 문제)'],
  [/^(rt\d|rtw|rtl|rtu)/, 'a Realtek network driver', 'Realtek 네트워크 드라이버'],
  [/^rtkv/, 'the Realtek sound driver', 'Realtek 사운드 드라이버'],
  [/^(killer|e22w|e2xw|bwc|bfl)/, 'a Killer network driver', 'Killer 네트워크 드라이버'],
  [/^(e1|e2|netwtw|netwbw|netwsw)/, 'an Intel network driver', 'Intel 네트워크 드라이버'],
  [/^(tcpip|ndis|netio|afd|wfp|fwpk)/, 'the network part of Windows, which mostly trips over the network driver', 'Windows 네트워크 구성 요소(대개 네트워크 드라이버 문제)'],
  [/^wintun/, "Tailscale's network adapter", 'Tailscale 네트워크 어댑터'],
  [/^vgk/, 'Riot Vanguard, the cheat protection of Valorant and League of Legends', '발로란트와 리그 오브 레전드의 부정행위 방지 프로그램 Riot Vanguard'],
  [/^(easyanticheat|bedaisy|faceit|xhunter)/, 'the cheat protection of a game', '게임의 부정행위 방지 프로그램'],
  [/^(ntfs|stor|vol|iastor|rst|nvme|disk|partmgr)/, 'the drive or its driver', '저장 장치 또는 그 드라이버'],
  [/^(usb|ucx|hid)/, 'a USB device or its driver', 'USB 장치 또는 그 드라이버'],
  [/^memory_corruption/, 'damaged memory', '메모리 손상'],
  [/^(nt$|ntoskrnl|ntkrnl|win32k|hal$|ci$)/, 'Windows itself', 'Windows 자체'],
]

const known = (code: number) => codes[code] ?? codes[code & 0x0fffffff] // 0x1000007E is a shorter report of 0x7E

/** 0x133 */
export const hex = (code: number) => `0x${code.toString(16).toUpperCase()}`

/** DPC_WATCHDOG_VIOLATION, or only the number if it is a rare one. */
export const stopName = (code: number) => known(code)?.[0] ?? hex(code)

export function stopHelp(code: number): string {
  const cause = known(code)?.[1]
  return t(code === 0 ? 'help_power' : cause ? `help_${cause}` : 'help_unknown')
}

export function driverName(file: string): string {
  const found = drivers.find(([start]) => start.test(file))
  return found ? `${file}, ${found[lang.code === 'ko' ? 2 : 1]}` : file
}

/** Codes have no address of their own that could be made up from the number, but the search finds them. */
export const stopPage = (code: number) => `https://learn.microsoft.com/${lang.code === 'ko' ? 'ko-kr' : 'en-us'}/search/?terms=${encodeURIComponent(`bug check ${hex(code)}`)}`
