<?php

use App\Http\Controllers\Api\Inventory\AdjustmentController;
use App\Http\Controllers\Api\Inventory\BalanceController;
use App\Http\Controllers\Api\Inventory\DriftReportController;
use App\Http\Controllers\Api\Inventory\LedgerController;
use App\Http\Controllers\Api\Inventory\LegacySnapshotController;
use App\Http\Controllers\Api\Inventory\LegacySnapshotVerificationController;
use App\Http\Controllers\Api\Inventory\OpeningBalanceController;
use App\Http\Controllers\Api\Inventory\ReceiptController;
use App\Http\Controllers\Api\Inventory\ReplayVerificationController;
use App\Http\Middleware\InventoryApiKey;
use App\Http\Middleware\ResolveInventoryTenant;
use Illuminate\Support\Facades\Route;

Route::prefix('inventory')
    ->middleware([InventoryApiKey::class, ResolveInventoryTenant::class])
    ->group(function (): void {
        Route::post('/opening-balances', [OpeningBalanceController::class, 'store']);
        Route::post('/receipts', [ReceiptController::class, 'store']);
        Route::post('/adjustments', [AdjustmentController::class, 'store']);
        Route::get('/balances', [BalanceController::class, 'index']);
        Route::get('/ledger', [LedgerController::class, 'index']);
        Route::post('/legacy-snapshots', [LegacySnapshotController::class, 'store']);
        Route::post('/legacy-snapshots/{snapshot}/verify', [LegacySnapshotVerificationController::class, 'store']);
        Route::get('/drift-reports/{report}', [DriftReportController::class, 'show']);
        Route::post('/replay/verify', [ReplayVerificationController::class, 'store']);
    });
