<?php

namespace Database\Factories\Inventory;

use App\Enums\Inventory\DriftReportStatus;
use App\Models\Inventory\InventoryDriftReport;
use App\Models\Inventory\LegacyStockSnapshot;
use App\Models\Inventory\Tenant;
use Illuminate\Database\Eloquent\Factories\Factory;

/** @extends Factory<InventoryDriftReport> */
class InventoryDriftReportFactory extends Factory
{
    protected $model = InventoryDriftReport::class;

    public function definition(): array
    {
        return [
            'tenant_id' => Tenant::factory(),
            'legacy_stock_snapshot_id' => LegacyStockSnapshot::factory(),
            'status' => DriftReportStatus::Passed,
            'checked_count' => 0,
            'drift_count' => 0,
            'started_at' => now(),
            'finished_at' => now(),
            'metadata' => [],
        ];
    }
}
