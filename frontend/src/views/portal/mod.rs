<<<<<<< Updated upstream
mod chrome;
mod locale;
mod messages;
mod payments;
mod portal;
mod profile;
mod proposals;
mod reminders;

pub use chrome::PortalChrome;
pub use locale::use_portal_locale_provider;
pub use messages::ClientMessages;
pub use payments::{ClientDocuments, ClientPayments};
pub use portal::{ClientHome, ClientUpdates, Landing};
pub use profile::ClientProfile;
pub use proposals::{ClientContract, ClientContracts, ClientProposal, ClientProposals};
pub use reminders::ClientReminders;
=======
mod portal;
>>>>>>> Stashed changes
