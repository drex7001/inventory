<?php

use App\Models\Inventory\InventoryActor;
use App\Models\Inventory\InventoryBalance;
use App\Models\Inventory\InventoryDriftLine;
use App\Models\Inventory\InventoryDriftReport;
use App\Models\Inventory\LegacyStockSnapshot;
use App\Models\Inventory\LegacyStockSnapshotLine;
use App\Models\Inventory\Location;
use App\Models\Inventory\Sku;
use App\Models\Inventory\StockLedgerEntry;
use App\Models\Inventory\Tenant;

it('connects the core inventory model relationships', function (): void {
    $tenant = Tenant::factory()->create();
    $sku = Sku::factory()->for($tenant)->create();
    $location = Location::factory()->for($tenant)->create();
    $balance = InventoryBalance::factory()->for($tenant)->for($sku)->for($location)->create();

    expect($balance->tenant->is($tenant))->toBeTrue()
        ->and($balance->sku->is($sku))->toBeTrue()
        ->and($balance->location->is($location))->toBeTrue();
});

it('keeps accepted ledger entries append-only through application models', function (): void {
    $tenant = Tenant::factory()->create();
    $sku = Sku::factory()->for($tenant)->create();
    $location = Location::factory()->for($tenant)->create();
    $actor = InventoryActor::factory()->for($tenant)->create();

    $entry = StockLedgerEntry::factory()->create([
        'tenant_id' => $tenant->id,
        'sku_id' => $sku->id,
        'location_id' => $location->id,
        'actor_id' => $actor->id,
    ]);

    expect(fn () => $entry->update(['quantity_delta' => 2]))->toThrow(RuntimeException::class);
    expect(fn () => $entry->delete())->toThrow(RuntimeException::class);
});

it('connects snapshot and drift report relationships', function (): void {
    $tenant = Tenant::factory()->create();
    $snapshot = LegacyStockSnapshot::factory()->for($tenant)->create();
    $snapshotLine = LegacyStockSnapshotLine::factory()->for($snapshot, 'snapshot')->for($tenant)->create();
    $report = InventoryDriftReport::factory()->for($tenant)->for($snapshot, 'snapshot')->create();
    $driftLine = InventoryDriftLine::factory()->for($tenant)->for($report, 'report')->create();

    expect($snapshotLine->snapshot->is($snapshot))->toBeTrue()
        ->and($report->snapshot->is($snapshot))->toBeTrue()
        ->and($driftLine->report->is($report))->toBeTrue();
});
