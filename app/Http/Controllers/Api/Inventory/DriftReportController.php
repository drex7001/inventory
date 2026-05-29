<?php

namespace App\Http\Controllers\Api\Inventory;

use App\Exceptions\Inventory\ReferenceNotFoundException;
use App\Models\Inventory\InventoryDriftReport;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class DriftReportController extends BaseInventoryController
{
    public function show(Request $request, int $report): JsonResponse
    {
        $tenant = $this->tenant($request);
        $driftReport = InventoryDriftReport::query()
            ->with('lines')
            ->where('tenant_id', $tenant->id)
            ->find($report);

        if (! $driftReport) {
            throw new ReferenceNotFoundException('report', ['report_id' => $report]);
        }

        return response()->json([
            'data' => [
                'report_id' => $driftReport->id,
                'snapshot_id' => $driftReport->legacy_stock_snapshot_id,
                'status' => $driftReport->status->value,
                'checked_count' => (int) $driftReport->checked_count,
                'drift_count' => (int) $driftReport->drift_count,
                'lines' => $driftReport->lines->map(fn ($line): array => [
                    'sku_code' => $line->sku_code,
                    'location_code' => $line->location_code,
                    'legacy_quantity' => (int) $line->legacy_quantity,
                    'inventory_quantity' => (int) $line->inventory_quantity,
                    'delta' => (int) $line->delta,
                    'classification' => $line->classification->value,
                ])->values(),
            ],
            'meta' => [],
        ]);
    }
}
