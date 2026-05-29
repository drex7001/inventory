<?php

namespace App\Http\Controllers\Api\Inventory;

use App\Exceptions\Inventory\ReferenceNotFoundException;
use App\Models\Inventory\LegacyStockSnapshot;
use App\Services\Inventory\LegacyParityVerifier;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class LegacySnapshotVerificationController extends BaseInventoryController
{
    public function store(Request $request, int $snapshot, LegacyParityVerifier $verifier): JsonResponse
    {
        $tenant = $this->tenant($request);
        $legacySnapshot = LegacyStockSnapshot::query()
            ->where('tenant_id', $tenant->id)
            ->find($snapshot);

        if (! $legacySnapshot) {
            throw new ReferenceNotFoundException('snapshot', ['snapshot_id' => $snapshot]);
        }

        $report = $verifier->verify($tenant, $legacySnapshot);

        return response()->json([
            'data' => [
                'report_id' => $report->id,
                'status' => $report->status->value,
                'checked_count' => (int) $report->checked_count,
                'drift_count' => (int) $report->drift_count,
            ],
            'meta' => [],
        ], 201);
    }
}
