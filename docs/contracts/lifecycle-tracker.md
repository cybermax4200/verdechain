# LifecycleTracker Contract

## Overview

The LifecycleTracker contract records and queries lifecycle events for products registered on the ProductRegistry. It supports batch operations, emission factor lookups via the CarbonOracle, and provides emission summaries per product.

## Data Structures

### LifecycleEvent

```rust
pub struct LifecycleEvent {
    pub id: u64,
    pub product_id: u64,
    pub stage: LifecycleStage,
    pub actor: Address,
    pub timestamp: u64,
    pub location: String,
    pub description: String,
    pub energy_used: i128,
    pub fuel_used: i128,
    pub waste_generated: i128,
    pub emissions: i128,
    pub metadata_ipfs: String,
}
```

### LifecycleStage

```rust
pub enum LifecycleStage {
    RawMaterialExtraction,
    Transportation,
    Manufacturing,
    Packaging,
    Distribution,
    Retail,
    Use,
    EndOfLife,
}
```

## Entry Points

### initialize / set_product_registry / set_carbon_oracle / transfer_admin

Admin configuration entry points gated by `require_stored_admin`.

### record_event

Records a lifecycle event for an active product.

| Parameter    | Type                 | Description                 |
| ------------ | -------------------- | --------------------------- |
| `caller`     | `Address`            | Address recording the event |
| `product_id` | `u64`                | Product identifier          |
| `data`       | `LifecycleEventData` | Event & resource metrics    |

**Events emitted:** `lifecycle_event_recorded`

### batch_record_events

Atomically records multiple lifecycle events.

| Parameter    | Type                      | Description                 |
| ------------ | ------------------------- | --------------------------- |
| `caller`     | `Address`                 | Address recording the batch |
| `product_id` | `u64`                     | Product identifier          |
| `batch`      | `Vec<LifecycleEventData>` | Array of event inputs       |

### get_lifecycle

Returns all events for a product, ordered by timestamp.

### get_event

Returns a single event by ID.

### get_emissions_summary

Returns aggregated emissions for a product, grouped by stage.

### get_event_count

Returns the total number of events recorded for a product.

## Cross-Contract Calls

The LifecycleTracker calls:

- **ProductRegistry**: Validates product existence and ownership
- **CarbonOracle**: Retrieves emission factors for the event's location and stage

## Error Codes

| Code | Error              | Description                        |
| ---- | ------------------ | ---------------------------------- |
| 300  | `ProductNotFound`  | Product does not exist in registry |
| 301  | `NotAuthorized`    | Caller is not authorized           |
| 302  | `InvalidStage`     | Lifecycle stage is invalid         |
| 303  | `InvalidEventData` | Event data failed validation       |
| 304  | `BatchTooLarge`    | Batch exceeds maximum size         |

## Testing

```bash
cargo test -p lifecycle_tracker
```
