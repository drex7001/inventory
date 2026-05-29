<?php

namespace Database\Factories\Inventory;

use App\Enums\Inventory\SnapshotLineStatus;
use App\Models\Inventory\LegacyStockSnapshot;
use App\Models\Inventory\LegacyStockSnapshotLine;
use Illuminate\Database\Eloquent\Factories\Factory;

/** @extends Factory<LegacyStockSnapshotLine> */
class LegacyStockSnapshotLineFactory extends Factory
{
    protected $model = LegacyStockSnapshotLine::class;

    public function definition(): array
    {
        return [
            'legacy_stock_snapshot_id' => LegacyStockSnapshot::factory(),
            'tenant_id' => TenantFactory::new(),
            'legacy_sku_code' => fake()->bothify('SKU-###'),
            'legacy_location_code' => fake()->bothify('WH-?'),
            'sku_id' => null,
            'location_id' => null,
            'quantity' => fake()->numberBetween(0, 100),
            'status' => SnapshotLineStatus::Unmapped,
            'error_code' => null,
            'error_message' => null,
            'metadata' => [],
        ];
    }
}
