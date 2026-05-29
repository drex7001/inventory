<?php

namespace Database\Factories\Inventory;

use App\Enums\Inventory\SnapshotStatus;
use App\Models\Inventory\LegacyStockSnapshot;
use App\Models\Inventory\Tenant;
use Illuminate\Database\Eloquent\Factories\Factory;

/** @extends Factory<LegacyStockSnapshot> */
class LegacyStockSnapshotFactory extends Factory
{
    protected $model = LegacyStockSnapshot::class;

    public function definition(): array
    {
        return [
            'tenant_id' => Tenant::factory(),
            'source_name' => 'legacy-mysql',
            'source_table' => 'stock_availability',
            'source_document' => 'snapshot-'.now()->format('YmdHis'),
            'status' => SnapshotStatus::Imported,
            'row_count' => 0,
            'failed_count' => 0,
            'imported_at' => now(),
            'metadata' => [],
        ];
    }
}
