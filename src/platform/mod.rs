//! Lo que cambia de un sistema a otro en la ventana y en los procesos. Los dos
//! módulos ofrecen las mismas funciones.

#[cfg(not(windows))]
mod other;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
pub use self::other::*;
#[cfg(windows)]
pub use self::windows::*;
