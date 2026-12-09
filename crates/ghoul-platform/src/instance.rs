//! Single instance handling with a named mutex and a local named pipe.

use std::path::Path;

use crate::PlatformError;

/// Returns the instance name for the current user session.
///
/// The name identifies one user, so separate Windows users can run their own
/// instance.
///
/// # Examples
///
/// ```
/// # use ghoul_platform::default_instance_name;
/// let name = default_instance_name();
/// assert!(name.starts_with("ghoul-"));
/// ```
pub fn default_instance_name() -> String {
    let user = std::env::var("USERNAME").unwrap_or_default();
    let cleaned: String = user
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(24)
        .collect();
    if cleaned.is_empty() {
        "ghoul-single-instance".to_string()
    } else {
        format!("ghoul-{cleaned}")
    }
}

/// Returns an instance name for the current user and an optional portable
/// directory.
///
/// A portable directory adds a stable hash to the name, so a portable instance
/// does not collide with a normal instance or with another portable directory.
///
/// # Examples
///
/// ```
/// # use std::path::Path;
/// # use ghoul_platform::instance_name;
/// let normal = instance_name(None);
/// let portable = instance_name(Some(Path::new(r"C:\GhoulTest")));
/// assert_ne!(normal, portable);
/// assert!(portable.starts_with(&normal));
/// ```
pub fn instance_name(portable: Option<&Path>) -> String {
    let normal = default_instance_name();
    match portable {
        Some(path) => format!("{normal}-p{:016x}", path_hash(path)),
        None => normal,
    }
}

fn path_hash(path: &Path) -> u64 {
    let mut text = path.to_string_lossy().replace('/', "\\").to_lowercase();
    while text.ends_with('\\') {
        text.pop();
    }
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The first instance of Ghoul holds this guard.
///
/// A second instance calls [`InstanceGuard::acquire`], gets `None`, forwards
/// its URI with [`forward`] and exits.
pub struct InstanceGuard {
    inner: imp::Guard,
}

impl InstanceGuard {
    /// Tries to become the only running instance.
    ///
    /// Returns `Ok(None)` when another instance already holds the mutex.
    ///
    /// # Errors
    ///
    /// Returns [`PlatformError::InvalidName`] for an unsafe name,
    /// [`PlatformError::Windows`] if the mutex cannot be created, and
    /// [`PlatformError::Unsupported`] on a non-Windows build.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use ghoul_platform::InstanceGuard;
    ///
    /// let guard = InstanceGuard::acquire("ghoul-example").expect("mutex");
    /// # drop(guard);
    /// ```
    pub fn acquire(name: &str) -> Result<Option<Self>, PlatformError> {
        imp::Guard::acquire(name).map(|guard| guard.map(|inner| Self { inner }))
    }

    /// Returns the instance name.
    pub fn name(&self) -> &str {
        self.inner.name()
    }

    /// Starts listening for forwarded launch URIs.
    ///
    /// The callback runs on a dedicated thread for every valid URI. An invalid
    /// URI is logged and ignored.
    ///
    /// # Errors
    ///
    /// Returns [`PlatformError::AlreadyListening`] if the server is already
    /// running, [`PlatformError::Windows`] if the pipe cannot be created, and
    /// [`PlatformError::Unsupported`] on a non-Windows build.
    pub fn listen<F>(&mut self, on_uri: F) -> Result<(), PlatformError>
    where
        F: Fn(String) + Send + 'static,
    {
        self.inner.listen(Box::new(on_uri))
    }
}

/// Sends a launch URI to the running instance.
///
/// The URI must parse as a `roblox-player:` URI. The call waits up to two
/// seconds for the pipe server.
///
/// # Errors
///
/// Returns [`PlatformError::InvalidName`] for an unsafe name,
/// [`PlatformError::InvalidUri`] if the URI does not parse,
/// [`PlatformError::Windows`] if the pipe cannot be reached, and
/// [`PlatformError::Unsupported`] on a non-Windows build.
///
/// # Examples
///
/// ```no_run
/// # use ghoul_platform::forward;
/// forward("ghoul-example", "roblox-player:1+launchmode:play").expect("forwarded");
/// ```
pub fn forward(name: &str, uri: &str) -> Result<(), PlatformError> {
    imp::forward(name, uri)
}

pub(crate) mod imp {
    #[cfg(windows)]
    mod windows {
        use std::io::{Read as _, Write as _};
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::thread::JoinHandle;
        use std::time::{Duration, Instant};

        use ghoul_core::LaunchUri;
        use windows::Win32::Foundation::{
            CloseHandle, ERROR_ALREADY_EXISTS, ERROR_PIPE_CONNECTED, GetLastError, HANDLE,
        };
        use windows::Win32::Storage::FileSystem::{
            FlushFileBuffers, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
        };
        use windows::Win32::System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
            PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
        };
        use windows::Win32::System::Threading::CreateMutexW;
        use windows::core::PCWSTR;

        use crate::PlatformError;

        const PIPE_BUFFER: u32 = 16 * 1024;

        /// The first instance guard.
        pub(crate) struct Guard {
            name: String,
            mutex: HANDLE,
            server: Option<Server>,
        }

        // SAFETY: a mutex handle is a kernel object. Windows permits closing
        // it and using it from any thread, and the guard never mutates the
        // handle after construction.
        unsafe impl Send for Guard {}
        // SAFETY: shared access only reads the name and the pipe state; all
        // mutating operations take `&mut self`.
        unsafe impl Sync for Guard {}

        impl Guard {
            pub(crate) fn acquire(name: &str) -> Result<Option<Self>, PlatformError> {
                if !valid_name(name) {
                    return Err(PlatformError::InvalidName {
                        name: name.to_string(),
                    });
                }
                let mutex_name = wide(&format!("Local\\{name}-mutex"));
                let mutex = unsafe { CreateMutexW(None, false, PCWSTR(mutex_name.as_ptr())) }
                    .map_err(|error| windows_error("CreateMutexW", &error))?;
                if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
                    close_handle(mutex, "CreateMutexW");
                    return Ok(None);
                }
                Ok(Some(Self {
                    name: name.to_string(),
                    mutex,
                    server: None,
                }))
            }

            pub(crate) fn name(&self) -> &str {
                &self.name
            }

            pub(crate) fn listen(
                &mut self,
                on_uri: Box<dyn Fn(String) + Send + 'static>,
            ) -> Result<(), PlatformError> {
                if self.server.is_some() {
                    return Err(PlatformError::AlreadyListening);
                }
                let pipe_path = format!("\\\\.\\pipe\\{}-pipe", self.name);
                let pipe_name = wide(&pipe_path);
                let handle = unsafe {
                    CreateNamedPipeW(
                        PCWSTR(pipe_name.as_ptr()),
                        PIPE_ACCESS_DUPLEX,
                        PIPE_TYPE_BYTE | PIPE_READMODE_BYTE,
                        PIPE_UNLIMITED_INSTANCES,
                        PIPE_BUFFER,
                        PIPE_BUFFER,
                        0,
                        None,
                    )
                };
                if handle.is_invalid() {
                    let code = unsafe { GetLastError() }.0;
                    return Err(PlatformError::Windows {
                        call: "CreateNamedPipeW",
                        code,
                    });
                }
                let stop = Arc::new(AtomicBool::new(false));
                let pipe = PipeHandle(handle);
                let thread_stop = Arc::clone(&stop);
                let thread = std::thread::Builder::new()
                    .name("ghoul-pipe".to_string())
                    .spawn(move || serve(pipe, thread_stop, on_uri))
                    .map_err(|source| PlatformError::Thread { source })?;
                self.server = Some(Server {
                    stop,
                    thread: Some(thread),
                    pipe_path,
                });
                Ok(())
            }
        }

        impl Drop for Guard {
            fn drop(&mut self) {
                self.server.take();
                close_handle(self.mutex, "CloseHandle");
            }
        }

        pub(crate) fn forward(name: &str, uri: &str) -> Result<(), PlatformError> {
            if !valid_name(name) {
                return Err(PlatformError::InvalidName {
                    name: name.to_string(),
                });
            }
            let parsed = LaunchUri::parse(uri).map_err(|_| PlatformError::InvalidUri)?;
            let message = parsed.to_uri();
            let pipe_path = format!("\\\\.\\pipe\\{name}-pipe");
            let pipe_error = |source: std::io::Error| PlatformError::Pipe {
                path: pipe_path.clone(),
                source,
            };
            let deadline = Instant::now() + Duration::from_secs(2);
            let mut pipe = loop {
                match std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(&pipe_path)
                {
                    Ok(pipe) => break pipe,
                    Err(source) if Instant::now() < deadline => {
                        let _ = source;
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    Err(source) => return Err(pipe_error(source)),
                }
            };
            pipe.write_all(message.as_bytes()).map_err(pipe_error)?;

            let (sender, receiver) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut reply = [0_u8; 1];
                let result = pipe.read(&mut reply);
                if let Err(error) = sender.send(result) {
                    tracing::trace!(%error, "the forward caller stopped waiting");
                }
            });
            match receiver.recv_timeout(Duration::from_secs(2)) {
                Ok(Ok(_)) => Ok(()),
                Ok(Err(source)) => Err(pipe_error(source)),
                Err(_) => Err(pipe_error(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "the running instance did not answer",
                ))),
            }
        }

        struct PipeHandle(HANDLE);

        // SAFETY: a pipe handle is a kernel object that can be used and closed
        // from any thread. Only the server thread reads from it, and only the
        // server thread closes it.
        unsafe impl Send for PipeHandle {}

        impl Drop for PipeHandle {
            fn drop(&mut self) {
                close_handle(self.0, "CloseHandle");
            }
        }

        struct Server {
            stop: Arc<AtomicBool>,
            thread: Option<JoinHandle<()>>,
            pipe_path: String,
        }

        impl Drop for Server {
            fn drop(&mut self) {
                self.stop.store(true, Ordering::SeqCst);
                match std::fs::OpenOptions::new()
                    .write(true)
                    .open(&self.pipe_path)
                {
                    Ok(mut pipe) => {
                        if let Err(error) = pipe.write_all(b"shutdown") {
                            tracing::debug!(%error, "pipe wakeup write failed");
                        }
                    }
                    Err(error) => tracing::debug!(%error, "pipe wakeup failed"),
                }
                if let Some(thread) = self.thread.take()
                    && thread.join().is_err()
                {
                    tracing::warn!("the pipe server thread stopped unexpectedly");
                }
            }
        }

        #[allow(clippy::needless_pass_by_value)]
        // The handle must close when the thread exits, and the stop flag and
        // callback are owned for the life of the thread.
        fn serve(
            pipe: PipeHandle,
            stop: Arc<AtomicBool>,
            on_uri: Box<dyn Fn(String) + Send + 'static>,
        ) {
            let mut buffer = [0_u8; PIPE_BUFFER as usize];
            loop {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                let connected = match unsafe { ConnectNamedPipe(pipe.0, None) } {
                    Ok(()) => true,
                    Err(error) => win32_code(&error) == ERROR_PIPE_CONNECTED.0,
                };
                if !connected {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    if let Err(error) = unsafe { DisconnectNamedPipe(pipe.0) } {
                        tracing::debug!(%error, "pipe reset failed");
                    }
                    std::thread::sleep(Duration::from_millis(25));
                    continue;
                }

                let mut read = 0_u32;
                match unsafe {
                    ReadFile(
                        pipe.0,
                        Some(buffer.as_mut_slice()),
                        Some(std::ptr::addr_of_mut!(read)),
                        None,
                    )
                } {
                    Ok(()) if !stop.load(Ordering::SeqCst) => {
                        let length = usize::try_from(read).unwrap_or(0).min(buffer.len());
                        if let Some(bytes) = buffer.get(..length) {
                            receive(bytes, &*on_uri);
                        }
                    }
                    Ok(()) => {}
                    Err(error) => tracing::debug!(%error, "pipe read failed"),
                }
                let ack = [1_u8];
                let mut written = 0_u32;
                if let Err(error) = unsafe {
                    WriteFile(
                        pipe.0,
                        Some(&ack),
                        Some(std::ptr::addr_of_mut!(written)),
                        None,
                    )
                } {
                    tracing::debug!(%error, "pipe ack failed");
                }
                // A disconnect discards data the client has not read yet, so
                // wait until the acknowledgement is consumed before resetting
                // the pipe for the next connection.
                if let Err(error) = unsafe { FlushFileBuffers(pipe.0) } {
                    tracing::debug!(%error, "pipe ack flush failed");
                }
                if let Err(error) = unsafe { DisconnectNamedPipe(pipe.0) } {
                    tracing::debug!(%error, "pipe disconnect failed");
                }
                if stop.load(Ordering::SeqCst) {
                    break;
                }
            }
        }

        fn receive(bytes: &[u8], on_uri: &(dyn Fn(String) + Send)) {
            let Ok(text) = std::str::from_utf8(bytes) else {
                tracing::warn!("ignored a forwarded URI that is not UTF-8");
                return;
            };
            match LaunchUri::parse(text) {
                Ok(uri) => on_uri(uri.to_uri()),
                Err(error) => tracing::warn!(%error, "ignored an invalid forwarded URI"),
            }
        }

        fn valid_name(name: &str) -> bool {
            !name.is_empty()
                && name.len() <= 64
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        }

        fn wide(text: &str) -> Vec<u16> {
            text.encode_utf16().chain(std::iter::once(0)).collect()
        }

        fn windows_error(call: &'static str, error: &windows::core::Error) -> PlatformError {
            PlatformError::Windows {
                call,
                code: win32_code(error),
            }
        }

        fn win32_code(error: &windows::core::Error) -> u32 {
            let raw = error.code().0;
            u32::from_ne_bytes(raw.to_ne_bytes()) & 0xFFFF
        }

        fn close_handle(handle: HANDLE, call: &'static str) {
            if let Err(error) = unsafe { CloseHandle(handle) } {
                tracing::debug!(%error, call, "closing a Windows handle failed");
            }
        }
    }

    #[cfg(windows)]
    pub(crate) use windows::{Guard, forward};

    #[cfg(not(windows))]
    mod other {
        use crate::PlatformError;

        pub(crate) struct Guard;

        impl Guard {
            pub(crate) fn acquire(_name: &str) -> Result<Option<Self>, PlatformError> {
                Err(PlatformError::Unsupported)
            }

            pub(crate) fn name(&self) -> &str {
                ""
            }

            pub(crate) fn listen(
                &mut self,
                _on_uri: Box<dyn Fn(String) + Send + 'static>,
            ) -> Result<(), PlatformError> {
                Err(PlatformError::Unsupported)
            }
        }

        pub(crate) fn forward(_name: &str, _uri: &str) -> Result<(), PlatformError> {
            Err(PlatformError::Unsupported)
        }
    }

    #[cfg(not(windows))]
    pub(crate) use other::{Guard, forward};
}

#[cfg(all(test, windows))]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    use std::path::Path;

    use super::{InstanceGuard, default_instance_name, forward, instance_name};

    fn test_name(label: &str) -> String {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let count = COUNTER.fetch_add(1, Ordering::Relaxed);
        format!("ghoul-test-{label}-{}-{count}", std::process::id())
    }

    #[test]
    fn portable_instance_names_are_distinct_and_stable() {
        let normal = instance_name(None);
        assert_eq!(normal, default_instance_name());

        let first = instance_name(Some(Path::new(r"C:\GhoulTest")));
        let same = instance_name(Some(Path::new(r"c:\ghoultest\")));
        let other = instance_name(Some(Path::new(r"C:\GhoulOther")));
        assert_eq!(first, same);
        assert_ne!(first, other);
        assert_ne!(first, normal);
        assert!(first.starts_with(&normal));
        assert!(first.len() <= 64);
    }

    #[test]
    fn a_second_instance_is_detected() {
        let name = test_name("mutex");
        let first = InstanceGuard::acquire(&name)
            .expect("mutex")
            .expect("first instance");
        assert!(InstanceGuard::acquire(&name).expect("probe").is_none());
        drop(first);
        assert!(InstanceGuard::acquire(&name).expect("mutex").is_some());
    }

    #[test]
    fn forwards_a_launch_uri() {
        let name = test_name("pipe");
        let mut guard = InstanceGuard::acquire(&name)
            .expect("mutex")
            .expect("first instance");
        let (sender, receiver) = std::sync::mpsc::channel();
        guard
            .listen(move |uri| {
                let _ = sender.send(uri);
            })
            .expect("listen");
        let uri = "roblox-player:1+launchmode:play+launchtime:1700";
        for _ in 0..3 {
            forward(&name, uri).expect("forward");
            let message = receiver
                .recv_timeout(Duration::from_secs(3))
                .expect("forwarded URI");
            assert_eq!(message, uri);
        }
    }

    #[test]
    fn rejects_an_invalid_uri() {
        let name = test_name("invalid");
        let guard = InstanceGuard::acquire(&name)
            .expect("mutex")
            .expect("first instance");
        assert!(forward(&name, "https://example.com").is_err());
        drop(guard);
    }

    #[test]
    fn rejects_unsafe_names() {
        assert!(InstanceGuard::acquire("bad name").is_err());
        assert!(InstanceGuard::acquire("").is_err());
    }
}
