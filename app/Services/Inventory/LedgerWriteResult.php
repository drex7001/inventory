<?php

namespace App\Services\Inventory;

use App\Models\Inventory\StockLedgerEntry;

final readonly class LedgerWriteResult
{
    public function __construct(
        public StockLedgerEntry $entry,
        public bool $idempotentReplay,
    ) {}
}
