package com.inventory.inventorymanagement.controller;

import com.inventory.inventorymanagement.dto.AuthResponse;
import com.inventory.inventorymanagement.dto.SetupStatusResponse;
import com.inventory.inventorymanagement.dto.UserResponse;
import com.inventory.inventorymanagement.entity.UserRole;
import com.inventory.inventorymanagement.exception.DuplicateResourceException;
import com.inventory.inventorymanagement.repository.UserRepository;
import com.inventory.inventorymanagement.service.SetupService;
import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.autoconfigure.web.servlet.WebMvcTest;
import org.springframework.boot.test.mock.mockito.MockBean;
import org.springframework.http.HttpStatus;
import org.springframework.http.MediaType;
import org.springframework.test.web.servlet.MockMvc;
import org.springframework.web.server.ResponseStatusException;

import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.eq;
import static org.mockito.Mockito.when;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.*;

@WebMvcTest(SetupController.class)
class SetupControllerTest {

    @Autowired MockMvc mockMvc;
    @MockBean SetupService setupService;
    @MockBean UserRepository userRepository;

    @Test
    void statusIsPublicAndReturnsSetupState() throws Exception {
        when(setupService.getStatus()).thenReturn(new SetupStatusResponse(false, true));

        mockMvc.perform(get("/api/v1/setup/status"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.initialized").value(false))
                .andExpect(jsonPath("$.setupAvailable").value(true));
    }

    @Test
    void createInitialAdminReturnsCreatedWhenTokenValid() throws Exception {
        when(setupService.createInitialAdmin(eq("one-time-token"), any())).thenReturn(
                new AuthResponse("admin.jwt.token", new UserResponse(1L, "Owner", "owner@roopam.local", UserRole.ADMIN)));

        mockMvc.perform(post("/api/v1/setup/admin")
                        .header("X-Setup-Token", "one-time-token")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("""
                                {"name":"Owner","email":"owner@roopam.local","password":"StrongPassword!2026"}
                                """))
                .andExpect(status().isCreated())
                .andExpect(jsonPath("$.token").value("admin.jwt.token"))
                .andExpect(jsonPath("$.user.role").value("ADMIN"));
    }

    @Test
    void createInitialAdminRejectsInvalidToken() throws Exception {
        when(setupService.createInitialAdmin(eq("bad"), any()))
                .thenThrow(new ResponseStatusException(HttpStatus.FORBIDDEN, "Invalid or missing setup token"));

        mockMvc.perform(post("/api/v1/setup/admin")
                        .header("X-Setup-Token", "bad")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("""
                                {"name":"Owner","email":"owner@roopam.local","password":"StrongPassword!2026"}
                                """))
                .andExpect(status().isForbidden());
    }

    @Test
    void createInitialAdminRejectsWhenAlreadyInitialized() throws Exception {
        when(setupService.createInitialAdmin(eq("one-time-token"), any()))
                .thenThrow(new DuplicateResourceException("Initial administrator setup has already been completed"));

        mockMvc.perform(post("/api/v1/setup/admin")
                        .header("X-Setup-Token", "one-time-token")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("""
                                {"name":"Owner","email":"owner@roopam.local","password":"StrongPassword!2026"}
                                """))
                .andExpect(status().isConflict());
    }
}
