<?php

namespace App\Services\Inventory;

use App\Enums\Inventory\SnapshotLineStatus;
use App\Enums\Inventory\SnapshotStatus;
use App\Models\Inventory\LegacyStockSnapshot;
use App\Models\Inventory\Location;
use App\Models\Inventory\Sku;
use App\Models\Inventory\Tenant;
use Illuminate\Support\Facades\DB;

class LegacySnapshotImporter
{
    public function import(Tenant $tenant, array $payload): LegacyStockSnapshot
    {
        return DB::transaction(function () use ($tenant, $payload): LegacyStockSnapshot {
            $rows = $payload['rows'] ?? [];
            $failedCount = 0;

            $snapshot = LegacyStockSnapshot::query()->create([
                'tenant_id' => $tenant->id,
                'source_name' => $payload['source_name'],
                'source_table' => $payload['source_table'] ?? null,
                'source_document' => $payload['source_document'] ?? null,
                'status' => SnapshotStatus::Pending->value,
                'row_count' => count($rows),
                'failed_count' => 0,
                'imported_at' => now(),
                'metadata' => $payload['metadata'] ?? [],
            ]);

            foreach ($rows as $row) {
                $sku = Sku::query()
                    ->where('tenant_id', $tenant->id)
                    ->where('sku_code', $row['sku_code'])
                    ->first();
                $location = Location::query()
                    ->where('tenant_id', $tenant->id)
                    ->where('location_code', $row['location_code'])
                    ->first();

                $status = $sku && $location ? SnapshotLineStatus::Mapped : SnapshotLineStatus::Unmapped;
                $errorCode = null;
                $errorMessage = null;

                if ($status === SnapshotLineStatus::Unmapped) {
                    $failedCount++;
                    $errorCode = 'inventory.unmapped_reference';
                    $errorMessage = 'SKU or location reference could not be mapped.';
                }

                $snapshot->lines()->create([
                    'tenant_id' => $tenant->id,
                    'legacy_sku_code' => $row['sku_code'],
                    'legacy_location_code' => $row['location_code'],
                    'sku_id' => $sku?->id,
                    'location_id' => $location?->id,
                    'quantity' => (int) $row['quantity'],
                    'status' => $status->value,
                    'error_code' => $errorCode,
                    'error_message' => $errorMessage,
                    'metadata' => $row['metadata'] ?? [],
                ]);
            }

            $snapshot->update([
                'status' => $failedCount > 0 ? SnapshotStatus::Failed->value : SnapshotStatus::Imported->value,
                'failed_count' => $failedCount,
            ]);

            return $snapshot->refresh()->load('lines');
        });
    }
}
