<?php

namespace App\Console\Commands;

use App\Models\Inventory\Tenant;
use App\Services\Inventory\ReplayVerifier;
use Illuminate\Console\Command;

class InventoryReplayVerify extends Command
{
    protected $signature = 'inventory:replay-verify {--tenant=} {--sku_code=} {--location_code=}';

    protected $description = 'Replay inventory ledger entries and compare them with stored balances.';

    public function handle(ReplayVerifier $verifier): int
    {
        $tenantCode = $this->option('tenant') ?: config('inventory.default_tenant_code', 'tes');
        $tenant = Tenant::query()->where('code', $tenantCode)->first();

        if (! $tenant) {
            $this->error("Inventory tenant [{$tenantCode}] was not found.");

            return self::FAILURE;
        }

        $result = $verifier->verify(
            tenant: $tenant,
            skuCode: $this->option('sku_code'),
            locationCode: $this->option('location_code'),
        );

        $this->line(json_encode($result, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES));

        return $result['status'] === 'passed' ? self::SUCCESS : self::FAILURE;
    }
}
