use super::{ChannelStateTracker, OrderType, SchedulerKind};
use crate::local_attachment::{LocalAdmissionRejection, LocalAttachmentState};
use burncloud_commerce_contracts::pricing::Currency;
use burncloud_supply_contracts::Channel;
use rand::Rng;
use std::{collections::HashMap, str::FromStr, sync::Arc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SelectionError {
    Unavailable,
    NoComparablePrice,
    OrderType,
}

impl SelectionError {
    pub(crate) fn rejected_by(self) -> &'static str {
        if self == Self::OrderType {
            "order_type"
        } else {
            "scheduler"
        }
    }

    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Unavailable | Self::OrderType => "no_available_channels",
            Self::NoComparablePrice => "no_comparable_price",
        }
    }
}

struct Candidate {
    priority: i64,
    weight: u32,
    price: Option<i128>,
    local_url: Option<String>,
    order_allowed: bool,
    enabled: bool,
}

#[derive(Default)]
struct SelectionDiagnostics {
    candidates_considered: usize,
    missing_from_plan: usize,
    disabled: usize,
    channel_unavailable: usize,
    breaker_unavailable: usize,
    local_lifecycle_rejected: usize,
    first_local_rejection: Option<(i32, LocalAdmissionRejection)>,
    local_attachment_missing: usize,
    local_identity_mismatch: usize,
    local_lifecycle_blocked: usize,
    local_unresolved: usize,
    local_faulted: usize,
    local_probe_unhealthy: usize,
    local_capacity_unavailable: usize,
    local_heartbeat_stale: usize,
    local_manager_epoch_mismatch: usize,
    local_manager_inactive: usize,
    local_concurrency_limit: usize,
    nonfinite_health: usize,
    order_type_rejected: usize,
    incomparable_price: usize,
}

pub(crate) struct StrictPlan {
    kind: SchedulerKind,
    model: String,
    candidates: HashMap<i32, Candidate>,
    local: Arc<LocalAttachmentState>,
    nonpositive_weight_exclusions: usize,
}

impl StrictPlan {
    pub(crate) async fn new(
        inputs: &crate::model_router::RouteInputs<'_>,
        channels: &[(Channel, i32)],
        local: Arc<LocalAttachmentState>,
    ) -> Self {
        let rates = inputs.exchange_rate.snapshot_nano_rates();
        let mut quotes = HashMap::new();
        let mut candidates = HashMap::new();
        let mut nonpositive_weight_exclusions = 0;
        for (channel, weight) in channels {
            if *weight <= 0 {
                nonpositive_weight_exclusions += 1;
                continue;
            }
            let region = channel.pricing_region.as_deref().filter(|s| !s.is_empty());
            let price = if let Some(quote) = quotes.get(&region.map(str::to_owned)) {
                *quote
            } else {
                let quote = inputs
                    .price_cache
                    .get(inputs.model, region)
                    .await
                    .and_then(|p| {
                        reference_price(p.input_price, p.output_price, &p.currency, &rates)
                    });
                quotes.insert(region.map(str::to_owned), quote);
                quote
            };
            let order_allowed = match inputs.request.order_type {
                OrderType::Budget {
                    max_price_nanodollars,
                } => price.map_or(max_price_nanodollars == i64::MAX, |p| {
                    p <= i128::from(max_price_nanodollars)
                }),
                _ => true,
            };
            candidates.insert(
                channel.id,
                Candidate {
                    order_allowed,
                    enabled: channel.status == 1,
                    priority: channel.priority,
                    weight: *weight as u32,
                    price,
                    local_url: (channel.tag.as_deref() == Some("burncloud-node-local"))
                        .then(|| channel.base_url.clone().unwrap_or_default()),
                },
            );
        }
        Self {
            kind: inputs
                .scheduler_kind
                .cloned()
                .unwrap_or(SchedulerKind::Balanced),
            model: inputs.model.to_owned(),
            candidates,
            local,
            nonpositive_weight_exclusions,
        }
    }

    pub(crate) fn pick(
        &self,
        ids: impl Iterator<Item = i32>,
        tracker: &ChannelStateTracker,
        request_id: Option<&str>,
        available: impl Fn(i32) -> bool,
    ) -> Result<i32, SelectionError> {
        let mut diagnostics = SelectionDiagnostics::default();
        let mut pool = Vec::new();
        for id in ids {
            let Some(entry) = self.candidates.get(&id) else {
                diagnostics.missing_from_plan += 1;
                continue;
            };
            diagnostics.candidates_considered += 1;
            if !entry.enabled {
                diagnostics.disabled += 1;
                continue;
            }
            if !tracker.is_available(id, Some(&self.model)) {
                diagnostics.channel_unavailable += 1;
                continue;
            }
            if !available(id) {
                diagnostics.breaker_unavailable += 1;
                continue;
            }
            if let Some(rejection) = entry
                .local_url
                .as_deref()
                .and_then(|url| self.local.lifecycle_rejection(id, &self.model, url))
            {
                diagnostics.local_lifecycle_rejected += 1;
                diagnostics
                    .first_local_rejection
                    .get_or_insert((id, rejection));
                match rejection {
                    LocalAdmissionRejection::AttachmentMissing => {
                        diagnostics.local_attachment_missing += 1;
                    }
                    LocalAdmissionRejection::IdentityMismatch => {
                        diagnostics.local_identity_mismatch += 1;
                    }
                    LocalAdmissionRejection::LifecycleBlocked => {
                        diagnostics.local_lifecycle_blocked += 1;
                    }
                    LocalAdmissionRejection::Unresolved => diagnostics.local_unresolved += 1,
                    LocalAdmissionRejection::Faulted => diagnostics.local_faulted += 1,
                    LocalAdmissionRejection::ProbeUnhealthy => {
                        diagnostics.local_probe_unhealthy += 1;
                    }
                    LocalAdmissionRejection::CapacityUnavailable => {
                        diagnostics.local_capacity_unavailable += 1;
                    }
                    LocalAdmissionRejection::HeartbeatStale => {
                        diagnostics.local_heartbeat_stale += 1;
                    }
                    LocalAdmissionRejection::ManagerEpochMismatch => {
                        diagnostics.local_manager_epoch_mismatch += 1;
                    }
                    LocalAdmissionRejection::ManagerInactive => {
                        diagnostics.local_manager_inactive += 1;
                    }
                    LocalAdmissionRejection::ConcurrencyLimit => {
                        diagnostics.local_concurrency_limit += 1;
                    }
                }
                continue;
            }
            let health = tracker.get_health_score(id, Some(&self.model));
            if matches!(self.kind, SchedulerKind::StabilityFirst) && !health.is_finite() {
                diagnostics.nonfinite_health += 1;
                continue;
            }
            pool.push((id, entry, health));
        }
        if pool.is_empty() {
            self.log_rejection(SelectionError::Unavailable, &diagnostics, request_id);
            return Err(SelectionError::Unavailable);
        }
        diagnostics.order_type_rejected = pool
            .iter()
            .filter(|(_, entry, _)| !entry.order_allowed)
            .count();
        if diagnostics.order_type_rejected == pool.len() {
            self.log_rejection(SelectionError::OrderType, &diagnostics, request_id);
            return Err(SelectionError::OrderType);
        }
        pool.retain(|(_, entry, _)| entry.order_allowed);
        let highest = pool
            .iter()
            .map(|(_, entry, _)| entry.priority)
            .max()
            .ok_or(SelectionError::Unavailable)?;
        pool.retain(|(_, entry, _)| entry.priority == highest);
        match self.kind {
            SchedulerKind::StabilityFirst => {
                let best = pool
                    .iter()
                    .map(|(_, _, score)| *score)
                    .fold(f64::NEG_INFINITY, f64::max);
                pool.retain(|(_, _, score)| *score == best);
            }
            SchedulerKind::PriceFirst => {
                let best = pool.iter().filter_map(|(_, entry, _)| entry.price).min();
                let Some(best) = best else {
                    diagnostics.incomparable_price = pool.len();
                    self.log_rejection(SelectionError::NoComparablePrice, &diagnostics, request_id);
                    return Err(SelectionError::NoComparablePrice);
                };
                pool.retain(|(_, entry, _)| entry.price == Some(best));
            }
            _ => {}
        }
        let weighted: Vec<_> = pool
            .iter()
            .map(|(id, entry, _)| (*id, entry.weight))
            .collect();
        Ok(weighted_pick(&weighted, &mut rand::thread_rng()))
    }

    // 只在调度失败时输出汇总，避免成功热路径产生日志或敏感请求数据。
    fn log_rejection(
        &self,
        error: SelectionError,
        diagnostics: &SelectionDiagnostics,
        request_id: Option<&str>,
    ) {
        tracing::warn!(
            request_id = ?request_id,
            first_local_rejection = ?diagnostics.first_local_rejection,
            model = %self.model,
            scheduler = ?self.kind,
            error_code = error.code(),
            rejected_by = error.rejected_by(),
            candidates_considered = diagnostics.candidates_considered,
            missing_from_plan = diagnostics.missing_from_plan,
            excluded_nonpositive_weight = self.nonpositive_weight_exclusions,
            disabled = diagnostics.disabled,
            channel_unavailable = diagnostics.channel_unavailable,
            breaker_unavailable = diagnostics.breaker_unavailable,
            local_lifecycle_rejected = diagnostics.local_lifecycle_rejected,
            local_attachment_missing = diagnostics.local_attachment_missing,
            local_identity_mismatch = diagnostics.local_identity_mismatch,
            local_lifecycle_blocked = diagnostics.local_lifecycle_blocked,
            local_unresolved = diagnostics.local_unresolved,
            local_faulted = diagnostics.local_faulted,
            local_probe_unhealthy = diagnostics.local_probe_unhealthy,
            local_capacity_unavailable = diagnostics.local_capacity_unavailable,
            local_heartbeat_stale = diagnostics.local_heartbeat_stale,
            local_manager_epoch_mismatch = diagnostics.local_manager_epoch_mismatch,
            local_manager_inactive = diagnostics.local_manager_inactive,
            local_concurrency_limit = diagnostics.local_concurrency_limit,
            nonfinite_health = diagnostics.nonfinite_health,
            order_type_rejected = diagnostics.order_type_rejected,
            incomparable_price = diagnostics.incomparable_price,
            "strict scheduler rejected request"
        );
    }
}

fn weighted_pick(candidates: &[(i32, u32)], rng: &mut impl Rng) -> i32 {
    if candidates.len() == 1 {
        return candidates[0].0;
    }
    let total: u128 = candidates
        .iter()
        .map(|(_, weight)| u128::from(*weight))
        .sum();
    let mut draw = rng.gen_range(0..total);
    for &(id, weight) in candidates {
        if draw < u128::from(weight) {
            return id;
        }
        draw -= u128::from(weight);
    }
    unreachable!("正权重候选的随机区间必须覆盖抽样值")
}

fn reference_price(
    input: i64,
    output: i64,
    currency: &str,
    rates: &HashMap<(Currency, Currency), i64>,
) -> Option<i128> {
    if input < 0 || output < 0 {
        return None;
    }
    let currency = Currency::from_str(currency).ok()?;
    let sum = i128::from(input).checked_add(i128::from(output))?;
    if currency == Currency::USD {
        return Some(sum);
    }
    let (numerator, denominator) = if let Some(&rate) = rates.get(&(currency, Currency::USD)) {
        if rate <= 0 {
            return None;
        }
        (sum.checked_mul(i128::from(rate))?, 1_000_000_000_i128)
    } else {
        let rate = *rates.get(&(Currency::USD, currency))?;
        if rate <= 0 {
            return None;
        }
        (sum.checked_mul(1_000_000_000)?, i128::from(rate))
    };
    numerator
        .checked_add(denominator / 2)?
        .checked_div(denominator)
}

#[cfg(test)]
#[path = "strict_tests.rs"]
mod tests;
