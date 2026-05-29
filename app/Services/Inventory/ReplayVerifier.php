<?php

namespace App\Services\Inventory;

use App\Exceptions\Inventory\ReferenceNotFoundException;
use App\Models\Inventory\InventoryBalance;
use App\Models\Inventory\Location;
use App\Models\Inventory\Sku;
use App\Models\Inventory\StockLedgerEntry;
use App\Models\Inventory\Tenant;

class ReplayVerifier
{
    public function verify(Tenant $tenant, ?string $skuCode = null, ?string $locationCode = null): array
    {
        $sku = $this->resolveSku($tenant, $skuCode);
        $location = $this->resolveLocation($tenant, $locationCode);

        $ledgerQuery = StockLedgerEntry::query()
            ->with(['sku', 'location'])
            ->where('tenant_id', $tenant->id)
            ->when($sku, fn ($query) => $query->where('sku_id', $sku->id))
            ->when($location, fn ($query) => $query->where('location_id', $location->id))
            ->orderBy('id');

        $expected = [];
        $labels = [];

        foreach ($ledgerQuery->get() as $entry) {
            $key = $entry->sku_id.':'.$entry->location_id;
            $expected[$key] = ($expected[$key] ?? 0) + (int) $entry->quantity_delta;
            $labels[$key] = [
                'sku_code' => $entry->sku->sku_code,
                'location_code' => $entry->location->location_code,
            ];
        }

        $balanceQuery = InventoryBalance::query()
            ->with(['sku', 'location'])
            ->where('tenant_id', $tenant->id)
            ->when($sku, fn ($query) => $query->where('sku_id', $sku->id))
            ->when($location, fn ($query) => $query->where('location_id', $location->id));

        $actual = [];

        foreach ($balanceQuery->get() as $balance) {
            $key = $balance->sku_id.':'.$balance->location_id;
            $actual[$key] = (int) $balance->on_hand;
            $labels[$key] = [
                'sku_code' => $balance->sku->sku_code,
                'location_code' => $balance->location->location_code,
            ];
        }

        $mismatches = [];

        foreach (array_unique([...array_keys($expected), ...array_keys($actual)]) as $key) {
            $expectedQuantity = $expected[$key] ?? 0;
            $actualQuantity = $actual[$key] ?? 0;

            if ($expectedQuantity === $actualQuantity) {
                continue;
            }

            $mismatches[] = [
                ...$labels[$key],
                'expected_on_hand' => $expectedQuantity,
                'actual_on_hand' => $actualQuantity,
                'delta' => $actualQuantity - $expectedQuantity,
            ];
        }

        return [
            'status' => count($mismatches) === 0 ? 'passed' : 'failed',
            'checked_count' => count(array_unique([...array_keys($expected), ...array_keys($actual)])),
            'mismatch_count' => count($mismatches),
            'mismatches' => $mismatches,
        ];
    }

    private function resolveSku(Tenant $tenant, ?string $skuCode): ?Sku
    {
        if (! is_string($skuCode) || trim($skuCode) === '') {
            return null;
        }

        $sku = Sku::query()->where('tenant_id', $tenant->id)->where('sku_code', $skuCode)->first();

        if (! $sku) {
            throw new ReferenceNotFoundException('sku', ['sku_code' => $skuCode]);
        }

        return $sku;
    }

    private function resolveLocation(Tenant $tenant, ?string $locationCode): ?Location
    {
        if (! is_string($locationCode) || trim($locationCode) === '') {
            return null;
        }

        $location = Location::query()->where('tenant_id', $tenant->id)->where('location_code', $locationCode)->first();

        if (! $location) {
            throw new ReferenceNotFoundException('location', ['location_code' => $locationCode]);
        }

        return $location;
    }
}
