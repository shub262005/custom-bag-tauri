package com.inventory.inventorymanagement.controller;

import com.inventory.inventorymanagement.dto.*;
import com.inventory.inventorymanagement.service.StaffUserService;
import jakarta.validation.Valid;
import org.springframework.http.HttpStatus;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.*;

import java.util.List;

@RestController
@RequestMapping("/api/v1/users")
public class StaffUserController {

    private final StaffUserService staffUserService;

    public StaffUserController(StaffUserService staffUserService) {
        this.staffUserService = staffUserService;
    }

    @GetMapping
    public ResponseEntity<List<StaffUserResponse>> listUsers() {
        return ResponseEntity.ok(staffUserService.listUsers());
    }

    @PostMapping
    public ResponseEntity<StaffUserResponse> createUser(@Valid @RequestBody CreateStaffUserRequest request) {
        return new ResponseEntity<>(staffUserService.createUser(request), HttpStatus.CREATED);
    }

    @PatchMapping("/{id}/role")
    public ResponseEntity<StaffUserResponse> updateRole(
            @PathVariable Long id,
            @Valid @RequestBody UpdateStaffRoleRequest request) {
        return ResponseEntity.ok(staffUserService.updateRole(id, request));
    }

    @PatchMapping("/{id}/status")
    public ResponseEntity<StaffUserResponse> updateStatus(
            @PathVariable Long id,
            @Valid @RequestBody UpdateStaffStatusRequest request) {
        return ResponseEntity.ok(staffUserService.updateStatus(id, request));
    }

    @PatchMapping("/{id}/password")
    public ResponseEntity<StaffUserResponse> resetPassword(
            @PathVariable Long id,
            @Valid @RequestBody ResetStaffPasswordRequest request) {
        return ResponseEntity.ok(staffUserService.resetPassword(id, request));
    }
}
