<?php

namespace App\Services\Inventory;

use App\Enums\Inventory\DriftClassification;
use App\Enums\Inventory\DriftReportStatus;
use App\Enums\Inventory\SnapshotLineStatus;
use App\Exceptions\Inventory\ReferenceNotFoundException;
use App\Models\Inventory\InventoryBalance;
use App\Models\Inventory\InventoryDriftReport;
use App\Models\Inventory\LegacyStockSnapshot;
use App\Models\Inventory\Tenant;
use Illuminate\Support\Facades\DB;

class LegacyParityVerifier
{
    public function verify(Tenant $tenant, LegacyStockSnapshot $snapshot): InventoryDriftReport
    {
        if ((int) $snapshot->tenant_id !== (int) $tenant->id) {
            throw new ReferenceNotFoundException('snapshot', ['snapshot_id' => $snapshot->id]);
        }

        return DB::transaction(function () use ($tenant, $snapshot): InventoryDriftReport {
            $report = InventoryDriftReport::query()->create([
                'tenant_id' => $tenant->id,
                'legacy_stock_snapshot_id' => $snapshot->id,
                'status' => DriftReportStatus::Passed->value,
                'checked_count' => 0,
                'drift_count' => 0,
                'started_at' => now(),
                'finished_at' => null,
                'metadata' => [],
            ]);

            $checkedCount = 0;
            $driftCount = 0;
            $mappedKeys = [];

            $snapshot->load('lines.sku', 'lines.location');

            foreach ($snapshot->lines as $line) {
                $classification = DriftClassification::Matched;
                $inventoryQuantity = 0;
                $delta = 0;

                if ($line->status !== SnapshotLineStatus::Mapped || ! $line->sku_id || ! $line->location_id) {
                    $classification = DriftClassification::UnmappedReference;
                    $delta = -((int) $line->quantity);
                } else {
                    $mappedKeys[$line->sku_id.':'.$line->location_id] = true;
                    $balance = InventoryBalance::query()
                        ->where('tenant_id', $tenant->id)
                        ->where('sku_id', $line->sku_id)
                        ->where('location_id', $line->location_id)
                        ->first();

                    if (! $balance) {
                        $classification = DriftClassification::MissingInInventory;
                        $inventoryQuantity = 0;
                    } else {
                        $inventoryQuantity = (int) $balance->on_hand;
                    }

                    $delta = $inventoryQuantity - (int) $line->quantity;

                    if ($classification === DriftClassification::Matched && $delta !== 0) {
                        $classification = DriftClassification::QuantityDrift;
                    }
                }

                if ($classification !== DriftClassification::Matched) {
                    $driftCount++;
                }

                $checkedCount++;

                $report->lines()->create([
                    'tenant_id' => $tenant->id,
                    'sku_id' => $line->sku_id,
                    'location_id' => $line->location_id,
                    'sku_code' => $line->sku?->sku_code ?? $line->legacy_sku_code,
                    'location_code' => $line->location?->location_code ?? $line->legacy_location_code,
                    'legacy_quantity' => (int) $line->quantity,
                    'inventory_quantity' => $inventoryQuantity,
                    'delta' => $delta,
                    'classification' => $classification->value,
                    'metadata' => [],
                ]);
            }

            $balances = InventoryBalance::query()
                ->with(['sku', 'location'])
                ->where('tenant_id', $tenant->id)
                ->get();

            foreach ($balances as $balance) {
                $key = $balance->sku_id.':'.$balance->location_id;

                if (isset($mappedKeys[$key])) {
                    continue;
                }

                $checkedCount++;
                $driftCount++;

                $report->lines()->create([
                    'tenant_id' => $tenant->id,
                    'sku_id' => $balance->sku_id,
                    'location_id' => $balance->location_id,
                    'sku_code' => $balance->sku->sku_code,
                    'location_code' => $balance->location->location_code,
                    'legacy_quantity' => 0,
                    'inventory_quantity' => (int) $balance->on_hand,
                    'delta' => (int) $balance->on_hand,
                    'classification' => DriftClassification::MissingInLegacy->value,
                    'metadata' => [],
                ]);
            }

            $report->update([
                'status' => $driftCount === 0 ? DriftReportStatus::Passed->value : DriftReportStatus::Failed->value,
                'checked_count' => $checkedCount,
                'drift_count' => $driftCount,
                'finished_at' => now(),
            ]);

            return $report->refresh()->load('lines');
        });
    }
}
