use std::{net::SocketAddr, sync::Arc};

use axum::{
    body::Bytes,
    extract::{ConnectInfo, Path, State},
    http::HeaderMap,
    Json,
};

use super::ApiResult;
use crate::http_map::api_failure;
use crate::ApiState;
use clients::application::portal::billing::*;

pub(super) async fn list_payments(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<PaymentsOverviewBody> {
    clients::application::portal::billing::list_payments(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn payment_receipt(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<PaymentReceiptBody> {
    clients::application::portal::billing::payment_receipt(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn create_stripe_checkout(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Json(body): Json<CreateCheckoutRequest>,
) -> ApiResult<CreateCheckoutResponse> {
    clients::application::portal::billing::create_stripe_checkout(&state, headers, body)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn stripe_webhook(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<WebhookAck> {
    clients::application::portal::billing::stripe_webhook(&state, headers, body.to_vec())
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn list_proposals(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<ProposalsListBody> {
    clients::application::portal::billing::list_proposals(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn get_proposal(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<ProposalDetailBody> {
    clients::application::portal::billing::get_proposal(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn list_proposal_comments(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<ProposalCommentsListBody> {
    clients::application::portal::billing::list_proposal_comments(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn add_proposal_comment(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<AddProposalCommentRequest>,
) -> ApiResult<ProposalCommentItem> {
    clients::application::portal::billing::add_proposal_comment(&state, headers, id, req)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn confirm_proposal(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<ConfirmProposalRequest>>,
) -> ApiResult<ConfirmProposalResponse> {
    clients::application::portal::billing::confirm_proposal(
        &state,
        peer,
        headers,
        id,
        body.map(|Json(v)| v),
    )
    .await
    .map(Json)
    .map_err(api_failure)
}

pub(super) async fn list_contracts(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> ApiResult<ContractsListBody> {
    clients::application::portal::billing::list_contracts(&state, headers)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn get_contract(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<ContractDetailBody> {
    clients::application::portal::billing::get_contract(&state, headers, id)
        .await
        .map(Json)
        .map_err(api_failure)
}

pub(super) async fn sign_contract(
    State(state): State<Arc<ApiState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<SignContractRequest>,
) -> ApiResult<SignContractResponse> {
    clients::application::portal::billing::sign_contract(&state, peer, headers, id, req)
        .await
        .map(Json)
        .map_err(api_failure)
}
