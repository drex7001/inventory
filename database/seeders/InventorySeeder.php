<?php

namespace Database\Seeders;

use App\Enums\Inventory\ActorType;
use App\Enums\Inventory\LocationType;
use App\Enums\Inventory\TenantStatus;
use App\Enums\Inventory\TrackingType;
use App\Models\Inventory\InventoryActor;
use App\Models\Inventory\Location;
use App\Models\Inventory\Sku;
use App\Models\Inventory\Tenant;
use Illuminate\Database\Seeder;

class InventorySeeder extends Seeder
{
    public function run(): void
    {
        $tenant = Tenant::query()->firstOrCreate(
            ['code' => config('inventory.default_tenant_code', 'tes')],
            ['name' => 'TES', 'status' => TenantStatus::Active->value],
        );

        InventoryActor::query()->firstOrCreate(
            ['tenant_id' => $tenant->id, 'external_ref' => 'system:inventory'],
            ['type' => ActorType::System->value, 'name' => 'Inventory System', 'active' => true],
        );

        InventoryActor::query()->firstOrCreate(
            ['tenant_id' => $tenant->id, 'external_ref' => 'migration:legacy'],
            ['type' => ActorType::Migration->value, 'name' => 'Legacy Migration', 'active' => true],
        );

        Sku::query()->firstOrCreate(
            ['tenant_id' => $tenant->id, 'sku_code' => 'SKU-001'],
            ['name' => 'Sample SKU 001', 'tracking_type' => TrackingType::Quantity->value, 'active' => true, 'metadata' => []],
        );

        Sku::query()->firstOrCreate(
            ['tenant_id' => $tenant->id, 'sku_code' => 'SKU-002'],
            ['name' => 'Sample SKU 002', 'tracking_type' => TrackingType::Quantity->value, 'active' => true, 'metadata' => []],
        );

        Location::query()->firstOrCreate(
            ['tenant_id' => $tenant->id, 'location_code' => 'WH-A'],
            ['name' => 'Warehouse A', 'type' => LocationType::Warehouse->value, 'active' => true, 'metadata' => []],
        );

        Location::query()->firstOrCreate(
            ['tenant_id' => $tenant->id, 'location_code' => 'STORE-A'],
            ['name' => 'Store A', 'type' => LocationType::Store->value, 'active' => true, 'metadata' => []],
        );
    }
}
