pub mod custom_http;
pub mod drivers;
pub mod llm;
pub mod security;
pub mod types;

pub(crate) const GENERATION_RESPONSE_ERROR: &str = "GENERATION_RESPONSE_UNKNOWN:";

pub(crate) fn generation_response_error(error: reqwest::Error) -> String {
    format!(
        "{GENERATION_RESPONSE_ERROR} Could not read the generation response: {}",
        error.without_url()
    )
}
