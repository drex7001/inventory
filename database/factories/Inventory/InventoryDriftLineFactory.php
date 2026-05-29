<?php

namespace Database\Factories\Inventory;

use App\Enums\Inventory\DriftClassification;
use App\Models\Inventory\InventoryDriftLine;
use App\Models\Inventory\InventoryDriftReport;
use App\Models\Inventory\Tenant;
use Illuminate\Database\Eloquent\Factories\Factory;

/** @extends Factory<InventoryDriftLine> */
class InventoryDriftLineFactory extends Factory
{
    protected $model = InventoryDriftLine::class;

    public function definition(): array
    {
        return [
            'inventory_drift_report_id' => InventoryDriftReport::factory(),
            'tenant_id' => Tenant::factory(),
            'sku_id' => null,
            'location_id' => null,
            'sku_code' => fake()->bothify('SKU-###'),
            'location_code' => fake()->bothify('WH-?'),
            'legacy_quantity' => 0,
            'inventory_quantity' => 0,
            'delta' => 0,
            'classification' => DriftClassification::Matched,
            'metadata' => [],
        ];
    }
}
