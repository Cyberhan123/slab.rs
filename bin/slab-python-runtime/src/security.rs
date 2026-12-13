use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};

use pyo3::prelude::*;
use pyo3::types::PyDict;

static INSTALLED: AtomicBool = AtomicBool::new(false);

pub fn install(py: Python<'_>) -> PyResult<()> {
    if INSTALLED.swap(true, Ordering::SeqCst) {
        return Ok(());
    }

    let setup = r#"import builtins
import sys

def _slab_blocked_builtin(*args, **kwargs):
    raise PermissionError("Python plugin ambient file and console access is blocked")

builtins.open = _slab_blocked_builtin
builtins.input = _slab_blocked_builtin
builtins.breakpoint = _slab_blocked_builtin

_SLAB_BLOCKED_AUDIT_EVENTS = {
    'open',
    # Starting a process. Each of these replaces the sidecar or adds a child.
    'os.system',
    'os.exec',
    'os.spawn',
    'os.posix_spawn',
    'os.fork',
    'os.startfile',
    'os.startfile/2',
    'subprocess.Popen',
    '_winapi.CreateProcess',
    # Changing a file without going through `open`.
    'os.remove',
    'os.rename',
    'os.rmdir',
    'os.truncate',
    'os.mkdir',
    'os.chmod',
    'os.utime',
    'os.link',
    'os.symlink',
    'os.scandir',
    'os.listdir',
    'shutil.copyfile',
    'shutil.copymode',
    'shutil.copystat',
    'shutil.copytree',
    'shutil.move',
    'shutil.rmtree',
    'socket.__new__',
    'socket.connect',
    'socket.bind',
    'ctypes.dlopen',
    'ctypes.dlsym',
    'os.putenv',
}

# The registry events are named after each `winreg` function, so they are
# matched by prefix rather than listed one by one.
_SLAB_BLOCKED_AUDIT_EVENT_PREFIXES = ('winreg.',)

def _slab_audit_hook(event, args):
    if event in _SLAB_BLOCKED_AUDIT_EVENTS or event.startswith(_SLAB_BLOCKED_AUDIT_EVENT_PREFIXES):
        raise PermissionError('Python plugin ambient operation is blocked: {}'.format(event))

sys.addaudithook(_slab_audit_hook)
"#;
    let code = CString::new(setup).expect("security setup contains no null bytes");
    py.run(&code, Some(&PyDict::new(py)), None)
}
