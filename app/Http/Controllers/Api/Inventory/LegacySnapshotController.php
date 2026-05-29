<?php

namespace App\Http\Controllers\Api\Inventory;

use App\Http\Requests\Inventory\LegacySnapshotImportRequest;
use App\Services\Inventory\LegacySnapshotImporter;
use Illuminate\Http\JsonResponse;

class LegacySnapshotController extends BaseInventoryController
{
    public function store(LegacySnapshotImportRequest $request, LegacySnapshotImporter $importer): JsonResponse
    {
        $snapshot = $importer->import($this->tenant($request), $request->validated());

        return response()->json([
            'data' => [
                'snapshot_id' => $snapshot->id,
                'status' => $snapshot->status->value,
                'row_count' => (int) $snapshot->row_count,
                'failed_count' => (int) $snapshot->failed_count,
            ],
            'meta' => [],
        ], 201);
    }
}
