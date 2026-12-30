use std::time::Duration;

use async_stream::try_stream;

use crate::{
    CancellationToken, CompletionStream, HintRequest, Provider, ProviderError, completion,
};

#[derive(Clone, Copy, Debug, Default)]
pub enum FakeScenario {
    #[default]
    Complete,
    QuotaExhausted,
    NetworkLoss,
    PartialReply,
    SlowStream(Duration),
}

#[derive(Default)]
pub struct FakeProvider {
    scenario: FakeScenario,
}

impl FakeProvider {
    pub fn new(scenario: FakeScenario) -> Self {
        Self { scenario }
    }
}

impl Provider for FakeProvider {
    fn complete(&self, _request: HintRequest, cancel: CancellationToken) -> CompletionStream {
        let scenario = self.scenario;
        completion(
            try_stream! {
                if matches!(scenario, FakeScenario::QuotaExhausted) {
                    Err(ProviderError::QuotaExhausted)?;
                }
                yield "Start by ".to_owned();
                match scenario {
                    FakeScenario::NetworkLoss => Err(ProviderError::TransportLost)?,
                    FakeScenario::PartialReply => Err(ProviderError::IncompleteReply)?,
                    FakeScenario::SlowStream(delay) => tokio::time::sleep(delay).await,
                    _ => {}
                }
                yield "listing what you know.".to_owned();
            },
            cancel,
        )
    }
}
