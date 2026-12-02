package com.inventory.inventorymanagement.dto;

import com.inventory.inventorymanagement.entity.UserRole;
import jakarta.validation.constraints.NotNull;

public record UpdateStaffRoleRequest(
        @NotNull(message = "Role is required")
        UserRole role
) {
}
