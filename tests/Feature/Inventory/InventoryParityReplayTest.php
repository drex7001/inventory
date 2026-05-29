<?php

use App\Models\Inventory\InventoryBalance;
use App\Models\Inventory\Location;
use App\Models\Inventory\Sku;
use App\Models\Inventory\Tenant;

beforeEach(function (): void {
    config(['inventory.api_key' => 'test-inventory-key']);

    $this->tenant = Tenant::factory()->create(['code' => 'tes']);
    $this->sku = Sku::factory()->for($this->tenant)->create(['sku_code' => 'SKU-001', 'active' => true]);
    $this->location = Location::factory()->for($this->tenant)->create(['location_code' => 'WH-A', 'active' => true]);
    $this->otherSku = Sku::factory()->for($this->tenant)->create(['sku_code' => 'SKU-002', 'active' => true]);
    $this->otherLocation = Location::factory()->for($this->tenant)->create(['location_code' => 'STORE-A', 'active' => true]);

    $this->headers = fn (array $extra = []): array => [
        ...[
            'X-Inventory-Api-Key' => 'test-inventory-key',
            'X-Tenant-Code' => 'tes',
        ],
        ...$extra,
    ];
});

it('imports legacy snapshots without mutating balances and creates passing parity reports', function (): void {
    $this->postJson('/api/inventory/opening-balances', [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
        'quantity' => 25,
        'actor_ref' => 'migration:legacy',
    ], ($this->headers)(['Idempotency-Key' => 'opening-parity-1']))->assertCreated();

    $snapshotId = $this->postJson('/api/inventory/legacy-snapshots', [
        'source_name' => 'legacy-mysql',
        'source_table' => 'stock_availability',
        'source_document' => 'snapshot-1',
        'rows' => [
            ['sku_code' => 'SKU-001', 'location_code' => 'WH-A', 'quantity' => 25],
        ],
    ], ($this->headers)())
        ->assertCreated()
        ->assertJsonPath('data.status', 'imported')
        ->assertJsonPath('data.failed_count', 0)
        ->json('data.snapshot_id');

    expect(InventoryBalance::query()->where('sku_id', $this->sku->id)->where('location_id', $this->location->id)->value('on_hand'))->toBe(25);

    $reportId = $this->postJson("/api/inventory/legacy-snapshots/{$snapshotId}/verify", [], ($this->headers)())
        ->assertCreated()
        ->assertJsonPath('data.status', 'passed')
        ->assertJsonPath('data.drift_count', 0)
        ->json('data.report_id');

    $this->getJson("/api/inventory/drift-reports/{$reportId}", ($this->headers)())
        ->assertOk()
        ->assertJsonPath('data.lines.0.classification', 'matched');
});

it('classifies quantity drift, missing inventory, missing legacy, and unmapped references', function (): void {
    $this->postJson('/api/inventory/opening-balances', [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
        'quantity' => 10,
        'actor_ref' => 'migration:legacy',
    ], ($this->headers)(['Idempotency-Key' => 'opening-parity-2']))->assertCreated();

    $this->postJson('/api/inventory/opening-balances', [
        'sku_code' => 'SKU-002',
        'location_code' => 'STORE-A',
        'quantity' => 4,
        'actor_ref' => 'migration:legacy',
    ], ($this->headers)(['Idempotency-Key' => 'opening-parity-3']))->assertCreated();

    $snapshotId = $this->postJson('/api/inventory/legacy-snapshots', [
        'source_name' => 'legacy-mysql',
        'rows' => [
            ['sku_code' => 'SKU-001', 'location_code' => 'WH-A', 'quantity' => 8],
            ['sku_code' => 'SKU-002', 'location_code' => 'WH-A', 'quantity' => 3],
            ['sku_code' => 'UNKNOWN', 'location_code' => 'WH-A', 'quantity' => 1],
        ],
    ], ($this->headers)())->assertCreated()->json('data.snapshot_id');

    $reportId = $this->postJson("/api/inventory/legacy-snapshots/{$snapshotId}/verify", [], ($this->headers)())
        ->assertCreated()
        ->assertJsonPath('data.status', 'failed')
        ->json('data.report_id');

    $classifications = $this->getJson("/api/inventory/drift-reports/{$reportId}", ($this->headers)())
        ->assertOk()
        ->json('data.lines.*.classification');

    expect($classifications)->toContain('quantity_drift')
        ->and($classifications)->toContain('missing_in_inventory')
        ->and($classifications)->toContain('missing_in_legacy')
        ->and($classifications)->toContain('unmapped_reference');
});

it('verifies ledger replay and detects direct balance corruption', function (): void {
    $this->postJson('/api/inventory/opening-balances', [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
        'quantity' => 10,
        'actor_ref' => 'migration:legacy',
    ], ($this->headers)(['Idempotency-Key' => 'opening-replay-1']))->assertCreated();

    $this->postJson('/api/inventory/receipts', [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
        'quantity' => 5,
        'actor_ref' => 'user:12',
    ], ($this->headers)(['Idempotency-Key' => 'receipt-replay-1']))->assertCreated();

    $this->postJson('/api/inventory/replay/verify', [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
    ], ($this->headers)())
        ->assertOk()
        ->assertJsonPath('data.status', 'passed')
        ->assertJsonPath('data.mismatch_count', 0);

    InventoryBalance::query()->where('sku_id', $this->sku->id)->where('location_id', $this->location->id)->update(['on_hand' => 99]);

    $this->postJson('/api/inventory/replay/verify', [
        'sku_code' => 'SKU-001',
        'location_code' => 'WH-A',
    ], ($this->headers)())
        ->assertOk()
        ->assertJsonPath('data.status', 'failed')
        ->assertJsonPath('data.mismatch_count', 1)
        ->assertJsonPath('data.mismatches.0.expected_on_hand', 15)
        ->assertJsonPath('data.mismatches.0.actual_on_hand', 99);
});

it('exposes replay verification through an artisan command', function (): void {
    $this->artisan('inventory:replay-verify', ['--tenant' => 'tes'])
        ->assertSuccessful()
        ->expectsOutputToContain('"status": "passed"');
});
