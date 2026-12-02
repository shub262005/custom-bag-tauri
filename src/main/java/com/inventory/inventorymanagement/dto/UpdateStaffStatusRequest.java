package com.inventory.inventorymanagement.dto;

import com.inventory.inventorymanagement.entity.UserStatus;
import jakarta.validation.constraints.NotNull;

public record UpdateStaffStatusRequest(
        @NotNull(message = "Status is required")
        UserStatus status
) {
}
