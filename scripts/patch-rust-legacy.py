#!/usr/bin/env python3
"""Source-level compatibility patch for the exact Rust 1.100.0 tree.
No binary header rewrites, undefined-symbol suppression, or OS-wide interposition.
"""
import argparse
from pathlib import Path
import difflib

parser=argparse.ArgumentParser()
parser.add_argument("root",type=Path)
parser.add_argument("--compiler",action="store_true")
args=parser.parse_args()
root=args.root

def edit(relative, transform):
    p=root/relative
    old=p.read_text()
    new=transform(old)
    assert old!=new, relative
    p.write_text(new)
    print("".join(difflib.unified_diff(old.splitlines(True),new.splitlines(True),
                                       "a/"+relative,"b/"+relative)),end="")

def replace_once(s, old, new):
    assert s.count(old)==1, (old[:120],s.count(old))
    return s.replace(old,new,1)

def clock(s):
    old="""        let mut t = MaybeUninit::uninit();
        cvt(unsafe { libc::clock_gettime(clock, t.as_mut_ptr()) }).unwrap();
        let t = unsafe { t.assume_init() };
        Timespec::new(t.tv_sec as i64, t.tv_nsec as i64).unwrap()"""
    new="""        // ARMv7 iOS 9: use the same OS clocks as historical Rust.
        // Match the exact clock semantics requested by std; no wall-clock
        // fallback for monotonic time. Wide math prevents tick overflow.
        #[cfg(all(target_os = "ios", target_arch = "arm"))]
        {
            if clock == libc::CLOCK_REALTIME {
                let mut t = MaybeUninit::<libc::timeval>::uninit();
                cvt(unsafe { libc::gettimeofday(t.as_mut_ptr(), core::ptr::null_mut()) }).unwrap();
                let t = unsafe { t.assume_init() };
                return Timespec::new(t.tv_sec as i64, (t.tv_usec as i64) * 1000).unwrap();
            }
            assert_eq!(clock, libc::CLOCK_UPTIME_RAW, "unsupported legacy clock id");
            #[repr(C)]
            struct Timebase { numer: u32, denom: u32 }
            unsafe extern "C" {
                fn mach_absolute_time() -> u64;
                fn mach_timebase_info(info: *mut Timebase) -> libc::kern_return_t;
            }
            let mut tb = Timebase { numer: 0, denom: 0 };
            assert_eq!(unsafe { mach_timebase_info(&mut tb) }, libc::KERN_SUCCESS);
            assert!(tb.numer != 0 && tb.denom != 0);
            let ns = u128::from(unsafe { mach_absolute_time() }) * u128::from(tb.numer) / u128::from(tb.denom);
            let secs = i64::try_from(ns / 1_000_000_000).unwrap();
            return Timespec::new(secs, (ns % 1_000_000_000) as i64).unwrap();
        }
        #[cfg(not(all(target_os = "ios", target_arch = "arm")))]
        {
            let mut t = MaybeUninit::uninit();
            cvt(unsafe { libc::clock_gettime(clock, t.as_mut_ptr()) }).unwrap();
            let t = unsafe { t.assume_init() };
            Timespec::new(t.tv_sec as i64, t.tv_nsec as i64).unwrap()
        }"""
    return replace_once(s,old,new)

def copy(s):
    a=s.index("    let clonefile_result = run_path_with_cstr(to,")
    b=s.index("    // Fall back to using",a)
    block=s[a:b].rstrip()
    assert "libc::fclonefileat" in block and "libc::EXDEV" in block
    return s[:a]+'    #[cfg(not(all(target_os = "ios", target_arch = "arm")))]\n    {\n'+"\n".join("    "+line if line else "" for line in block.splitlines())+'\n    }\n\n'+s[b:]

edit("library/std/src/sys/pal/unix/time.rs",clock)
edit("library/std/src/sys/fs/unix.rs",copy)
if args.compiler:
    edit("compiler/rustc_target/src/spec/base/apple/mod.rs",
         lambda s:replace_once(s,
           '            (Os::MacOs, crate::spec::Arch::AArch64, _) => (11, 0, 0),',
           '            (Os::IOs, crate::spec::Arch::Arm, Env::Unspecified)\n'
           '                if target.llvm_target == "armv7-apple-ios" => (9, 0, 0),\n'
           '            (Os::MacOs, crate::spec::Arch::AArch64, _) => (11, 0, 0),'))
    edit("compiler/rustc_session/src/session.rs",
         lambda s:replace_once(s,
           "                    let os_min = apple::OSVersion::os_minimum_deployment_target(&self.target.os);",
           '                    let os_min = if self.target.llvm_target == "armv7-apple-ios" {\n'
           '                        min\n'
           '                    } else {\n'
           '                        apple::OSVersion::os_minimum_deployment_target(&self.target.os)\n'
           '                    };'))
