//! All that depends on the provider. It is written for Anthropic's Messages API, the likeliest choice.

/// Scheme and host. Tests bring their own, so that nothing ever reaches the real service.
pub(crate) const ADDRESS: &str = "https://api.anthropic.com";
