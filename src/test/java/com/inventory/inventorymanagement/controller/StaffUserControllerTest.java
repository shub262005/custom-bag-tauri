package com.inventory.inventorymanagement.controller;

import com.inventory.inventorymanagement.dto.StaffUserResponse;
import com.inventory.inventorymanagement.entity.UserRole;
import com.inventory.inventorymanagement.entity.UserStatus;
import com.inventory.inventorymanagement.repository.UserRepository;
import com.inventory.inventorymanagement.service.StaffUserService;
import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.autoconfigure.web.servlet.WebMvcTest;
import org.springframework.boot.test.mock.mockito.MockBean;
import org.springframework.http.MediaType;
import org.springframework.test.web.servlet.MockMvc;

import java.time.LocalDateTime;
import java.util.List;

import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.eq;
import static org.mockito.Mockito.when;
import static org.springframework.security.test.web.servlet.request.SecurityMockMvcRequestPostProcessors.user;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.*;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.*;

@WebMvcTest(StaffUserController.class)
class StaffUserControllerTest {

    @Autowired MockMvc mockMvc;
    @MockBean StaffUserService staffUserService;
    @MockBean UserRepository userRepository;

    @Test
    void anonymousAndNonAdminUsersAreDenied() throws Exception {
        mockMvc.perform(get("/api/v1/users")).andExpect(status().isUnauthorized());

        for (String role : List.of("CASHIER", "INVENTORY_MANAGER")) {
            var staff = user(role.toLowerCase()).roles(role);
            mockMvc.perform(get("/api/v1/users").with(staff)).andExpect(status().isForbidden());
            mockMvc.perform(post("/api/v1/users").with(staff)
                            .contentType(MediaType.APPLICATION_JSON)
                            .content("{\"name\":\"Test\",\"email\":\"t@roopam.local\",\"password\":\"Password123\",\"role\":\"CASHIER\"}"))
                    .andExpect(status().isForbidden());
            mockMvc.perform(patch("/api/v1/users/2/status").with(staff)
                            .contentType(MediaType.APPLICATION_JSON)
                            .content("{\"status\":\"INACTIVE\"}"))
                    .andExpect(status().isForbidden());
        }
    }

    @Test
    void adminCanListCreateUpdateAndResetPassword() throws Exception {
        var admin = user("admin@roopam.local").roles("ADMIN");
        var created = new StaffUserResponse(2L, "Cashier One", "cashier@roopam.local",
                UserRole.CASHIER, UserStatus.ACTIVE, LocalDateTime.now(), LocalDateTime.now());
        when(staffUserService.listUsers()).thenReturn(List.of(created));
        when(staffUserService.createUser(any())).thenReturn(created);
        when(staffUserService.updateRole(eq(2L), any())).thenReturn(
                new StaffUserResponse(2L, "Cashier One", "cashier@roopam.local",
                        UserRole.INVENTORY_MANAGER, UserStatus.ACTIVE, created.createdAt(), created.updatedAt()));
        when(staffUserService.updateStatus(eq(2L), any())).thenReturn(
                new StaffUserResponse(2L, "Cashier One", "cashier@roopam.local",
                        UserRole.INVENTORY_MANAGER, UserStatus.INACTIVE, created.createdAt(), created.updatedAt()));
        when(staffUserService.resetPassword(eq(2L), any())).thenReturn(created);

        mockMvc.perform(get("/api/v1/users").with(admin))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$[0].email").value("cashier@roopam.local"))
                .andExpect(jsonPath("$[0].passwordHash").doesNotExist());

        mockMvc.perform(post("/api/v1/users").with(admin)
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"name\":\"Cashier One\",\"email\":\"cashier@roopam.local\",\"password\":\"Password123\",\"role\":\"CASHIER\"}"))
                .andExpect(status().isCreated())
                .andExpect(jsonPath("$.id").value(2));

        mockMvc.perform(patch("/api/v1/users/2/role").with(admin)
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"role\":\"INVENTORY_MANAGER\"}"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.role").value("INVENTORY_MANAGER"));

        mockMvc.perform(patch("/api/v1/users/2/status").with(admin)
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"status\":\"INACTIVE\"}"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.status").value("INACTIVE"));

        mockMvc.perform(patch("/api/v1/users/2/password").with(admin)
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"newPassword\":\"NewPass!2026\"}"))
                .andExpect(status().isOk());
    }

    @Test
    void lastAdminDeactivationReturnsBadRequest() throws Exception {
        var admin = user("admin@roopam.local").roles("ADMIN");
        when(staffUserService.updateStatus(eq(1L), any()))
                .thenThrow(new IllegalArgumentException("Cannot deactivate the last active administrator"));

        mockMvc.perform(patch("/api/v1/users/1/status").with(admin)
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{\"status\":\"INACTIVE\"}"))
                .andExpect(status().isBadRequest())
                .andExpect(jsonPath("$.message").value("Cannot deactivate the last active administrator"));
    }
}
