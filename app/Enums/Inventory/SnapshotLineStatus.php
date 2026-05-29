<?php

namespace App\Enums\Inventory;

enum SnapshotLineStatus: string
{
    case Mapped = 'mapped';
    case Unmapped = 'unmapped';
    case Invalid = 'invalid';
}
