//! The connect part of the attach client: the link to the attach socket of a program, made through the OPEN private folder.
//!
//! Pattern: Facade over the connect of the node of this build (`fs-os-unix-peer`). Deviation: none.
//!
//! What the node checks, per system (the facts are the node's; this part adds the name and the state that says why):
//! 1. Linux and Android: the folder is the OPEN handle the caller judged (`open_private`), the socket is reached as
//!    `/proc/self/fd/<folder>/attach`, never through the path of the folder again, so a swap of the folder after the judge changes
//!    nothing. The entry is looked at without following a link: a link or another type is refused (`wrong-kind`), an entry of another
//!    user is refused (`not-trusted`) before the connect; after the connect the credentials of the server (`SO_PEERCRED`) must name
//!    this user, else the link is dropped without a byte (`not-trusted`).
//! 2. Apple systems: the node has no way yet to name a folder by its handle and answers away (`away`); there is no judged-path fallback
//!    in this part, a card of the node.
//! 3. Windows: no Unix sockets here; the node answers away.
//!
//! The host's per-word checks stay the authority: this part only decides whether a hello is read at all.

use fs_core_os::{ListenPlace, PrivateFolder, Refusal};
use fs_core_value::{CheckedName as _, ProviderName};

use crate::{AttachClient, AttachError, Stamper};

/// The name of the attach socket below the private folder of a program.
pub const ATTACH_NAME: &str = "attach";

/// Why the connect to the attach socket gave no client.
#[derive(Debug)]
#[non_exhaustive]
pub enum ConnectRefused {
    /// The node refused or has no such part: the code says why (`wrong-kind`, `not-trusted`, `gone`, `away` words ...).
    Node(&'static str),
    /// The link is made, but the hello of the host did not come.
    NoHello(AttachError),
}

/// Connects to the attach socket of a program through the open private folder `folder` (the folder of that program, judged by the caller)
/// and reads the hello.
///
/// # Errors
/// [`ConnectRefused::Node`] with the stable code of the node's refusal, [`ConnectRefused::NoHello`] when the host sends no hello.
pub fn connect_attach<T: Stamper>(
    folder: &PrivateFolder,
    stamper: T,
) -> Result<AttachClient<fs_core_os::Link, T>, ConnectRefused> {
    let name = ProviderName::parse(ATTACH_NAME).map_err(|_| ConnectRefused::Node("bad-name"))?;
    let link = fs_os_unix_peer::this_node()
        .link()
        .connect(&ListenPlace::new(folder, &name))
        .map_err(|refusal: Refusal| ConnectRefused::Node(refusal.code()))?;
    AttachClient::connect(link, stamper).map_err(ConnectRefused::NoHello)
}
