<?php

use App\Models\Inventory\InventoryBalance;
use App\Models\Inventory\Location;
use App\Models\Inventory\Sku;
use App\Models\Inventory\StockLedgerEntry;
use App\Models\Inventory\Tenant;

beforeEach(function (): void {
    config(['inventory.api_key' => 'test-inventory-key']);

    $this->tenant = Tenant::factory()->create(['code' => 'tes']);
    $this->sku = Sku::factory()->for($this->tenant)->create(['sku_code' => 'SKU-001', 'active' => true]);
    $this->location = Location::factory()->for($this->tenant)->create(['location_code' => 'WH-A', 'active' => true]);

    $this->headers = fn (array $extra = []): array => [
        ...[
            'X-Inventory-Api-Key' => 'test-inventory-key',
            'X-Tenant-Code' => 'tes',
        ],
        ...$extra,
    ];
});

it('creates an opening balance ledger entry and projected balance', function (): void {
    $this->postJson('/api/inventory/opening-balances', [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
        'quantity' => 25,
        'actor_ref' => 'migration:legacy',
        'source_type' => 'legacy_stock_availability',
        'source_id' => 'row-123',
    ], ($this->headers)(['Idempotency-Key' => 'opening-SKU-001-WH-A']))
        ->assertCreated()
        ->assertJsonPath('data.movement_type', 'opening_balance')
        ->assertJsonPath('data.quantity_delta', 25)
        ->assertJsonPath('data.resulting_on_hand', 25)
        ->assertJsonPath('meta.idempotent_replay', false);

    expect(StockLedgerEntry::query()->count())->toBe(1)
        ->and(InventoryBalance::query()->first()->on_hand)->toBe(25);
});

it('replays identical idempotent writes and rejects idempotency conflicts', function (): void {
    $payload = [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
        'quantity' => 25,
        'actor_ref' => 'migration:legacy',
    ];

    $this->postJson('/api/inventory/opening-balances', $payload, ($this->headers)(['Idempotency-Key' => 'same-key']))
        ->assertCreated();

    $this->postJson('/api/inventory/opening-balances', $payload, ($this->headers)(['Idempotency-Key' => 'same-key']))
        ->assertOk()
        ->assertJsonPath('meta.idempotent_replay', true);

    $this->postJson('/api/inventory/opening-balances', [
        ...$payload,
        'quantity' => 26,
    ], ($this->headers)(['Idempotency-Key' => 'same-key']))
        ->assertStatus(409)
        ->assertJsonPath('error.code', 'inventory.idempotency_conflict');

    expect(StockLedgerEntry::query()->count())->toBe(1);
});

it('records receipts and adjustment outs while rejecting negative on-hand movements', function (): void {
    $this->postJson('/api/inventory/receipts', [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
        'quantity' => 10,
        'actor_ref' => 'user:12',
        'source_type' => 'purchase_order',
        'source_id' => 'PO-1',
    ], ($this->headers)(['Idempotency-Key' => 'receipt-1']))
        ->assertCreated()
        ->assertJsonPath('data.resulting_on_hand', 10);

    $this->postJson('/api/inventory/adjustments', [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
        'direction' => 'out',
        'quantity' => 3,
        'reason_code' => 'cycle_count',
        'actor_ref' => 'user:12',
    ], ($this->headers)(['Idempotency-Key' => 'adjustment-out-1']))
        ->assertCreated()
        ->assertJsonPath('data.quantity_delta', -3)
        ->assertJsonPath('data.resulting_on_hand', 7);

    $this->postJson('/api/inventory/adjustments', [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
        'direction' => 'out',
        'quantity' => 100,
        'reason_code' => 'cycle_count',
        'actor_ref' => 'user:12',
    ], ($this->headers)(['Idempotency-Key' => 'adjustment-out-2']))
        ->assertStatus(409)
        ->assertJsonPath('error.code', 'inventory.negative_on_hand');

    $this->postJson('/api/inventory/adjustments', [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
        'direction' => 'out',
        'quantity' => 1,
        'actor_ref' => 'user:12',
    ], ($this->headers)(['Idempotency-Key' => 'adjustment-out-3']))
        ->assertUnprocessable()
        ->assertJsonPath('error.code', 'inventory.reason_required');
});

it('records corrections as new additive ledger entries', function (): void {
    $this->postJson('/api/inventory/opening-balances', [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
        'quantity' => 10,
        'actor_ref' => 'migration:legacy',
    ], ($this->headers)(['Idempotency-Key' => 'opening-correction-1']))->assertCreated();

    $this->postJson('/api/inventory/adjustments', [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
        'movement_type' => 'correction',
        'direction' => 'out',
        'quantity' => 2,
        'reason_code' => 'cycle_count',
        'actor_ref' => 'user:12',
    ], ($this->headers)(['Idempotency-Key' => 'correction-1']))
        ->assertCreated()
        ->assertJsonPath('data.movement_type', 'correction')
        ->assertJsonPath('data.quantity_delta', -2)
        ->assertJsonPath('data.resulting_on_hand', 8);

    expect(StockLedgerEntry::query()->count())->toBe(2)
        ->and(InventoryBalance::query()->first()->on_hand)->toBe(8);
});

it('reads balances and ledger history with filters', function (): void {
    $this->postJson('/api/inventory/opening-balances', [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
        'quantity' => 25,
        'actor_ref' => 'migration:legacy',
    ], ($this->headers)(['Idempotency-Key' => 'opening-1']))->assertCreated();

    $this->postJson('/api/inventory/receipts', [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
        'quantity' => 8,
        'actor_ref' => 'user:12',
    ], ($this->headers)(['Idempotency-Key' => 'receipt-2']))->assertCreated();

    $this->getJson('/api/inventory/balances?sku_code=SKU-001&location_code=WH-A', ($this->headers)())
        ->assertOk()
        ->assertJsonPath('data.0.on_hand', 33)
        ->assertJsonPath('data.0.sellable', 33);

    $this->getJson('/api/inventory/ledger?movement_type=receipt', ($this->headers)())
        ->assertOk()
        ->assertJsonCount(1, 'data')
        ->assertJsonPath('data.0.movement_type', 'receipt')
        ->assertJsonPath('data.0.actor_ref', 'user:12');
});

it('returns a zero balance for valid sku and location pairs without movements', function (): void {
    $this->getJson('/api/inventory/balances?sku_code=SKU-001&location_code=WH-A', ($this->headers)())
        ->assertOk()
        ->assertJsonPath('data.0.on_hand', 0)
        ->assertJsonPath('data.0.sellable', 0);
});
