package com.inventory.inventorymanagement.service;

import com.inventory.inventorymanagement.dto.*;

import java.util.List;

public interface StaffUserService {
    List<StaffUserResponse> listUsers();
    StaffUserResponse createUser(CreateStaffUserRequest request);
    StaffUserResponse updateRole(Long id, UpdateStaffRoleRequest request);
    StaffUserResponse updateStatus(Long id, UpdateStaffStatusRequest request);
    StaffUserResponse resetPassword(Long id, ResetStaffPasswordRequest request);
}
