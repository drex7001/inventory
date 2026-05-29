<?php

namespace App\Enums\Inventory;

enum MovementType: string
{
    case OpeningBalance = 'opening_balance';
    case Receipt = 'receipt';
    case AdjustmentIn = 'adjustment_in';
    case AdjustmentOut = 'adjustment_out';
    case Damage = 'damage';
    case Loss = 'loss';
    case Correction = 'correction';

    public function requiresReasonCode(): bool
    {
        return in_array($this, [
            self::AdjustmentOut,
            self::Damage,
            self::Loss,
            self::Correction,
        ], true);
    }

    public function signedDelta(int $quantity, ?string $direction = null): int
    {
        return match ($this) {
            self::OpeningBalance, self::Receipt, self::AdjustmentIn => $quantity,
            self::AdjustmentOut, self::Damage, self::Loss => -$quantity,
            self::Correction => $direction === 'out' ? -$quantity : $quantity,
        };
    }
}
