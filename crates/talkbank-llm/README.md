# talkbank-llm

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/crates/talkbank-llm/README.md)

HTTP implementation of the `talkbank-transform` judgment-provider interface.
The Chatter CLI uses this crate for explicitly requested model-assisted work;
ordinary CHAT parsing and validation remain in the shared, model-free crates.

`HttpJudgmentProvider` uses `HttpProviderConfig` and the typed `ApiKey`,
`RetryCount` and `TimeoutSecs` configuration values. `ResponseCache` and
`CachePath` support response caching. Transport and response failures are
returned through the transform's provider error contract.

A reply counts only if the endpoint says the model finished it
(`finish_reason` `stop`) and its text is a judgment. Anything else is an error
and is not cached. Transport errors and HTTP 408, 409, 429 and 5xx are retried
after a wait that starts near a second and levels off at 8 to 16 seconds. An
endpoint's own `Retry-After` is followed instead, unless it asks for more than
two minutes, which is an error. `HttpProviderConfig::notify` receives a
`ProviderNotice` for each retry and for each unusable cached reply.

`ApiKey` never prints its value. The HTTP client's own trace log does: it
writes the raw request, key included, through the `log` crate. The Chatter CLI
compiles that level out (the `log` crate's `max_level_debug` feature). A
program of your own that uses this crate should do the same.

Model-assisted requests send their supplied content to the configured endpoint.
Review data-sharing permissions before enabling them. Do not put API keys or
private transcript content in bug reports or checked-in configuration.

This crate is included in the CLI's publication dependency closure; it is not a
standalone executable. See the [Chatter book](https://talkbank.github.io/chatter/)
and generated Rust API documentation for integration details. Pre-1.0 API changes
are recorded in the repository changelog.
