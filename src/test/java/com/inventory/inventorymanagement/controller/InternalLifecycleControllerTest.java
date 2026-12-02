package com.inventory.inventorymanagement.controller;

import com.inventory.inventorymanagement.repository.UserRepository;
import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.autoconfigure.web.servlet.WebMvcTest;
import org.springframework.boot.test.mock.mockito.MockBean;
import org.springframework.test.context.TestPropertySource;
import org.springframework.test.web.servlet.MockMvc;

import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.status;

@WebMvcTest(InternalLifecycleController.class)
@TestPropertySource(properties = "app.internal.shutdown-token=secret-shutdown-token")
class InternalLifecycleControllerTest {

    @Autowired MockMvc mockMvc;
    @MockBean UserRepository userRepository;

    @Test
    void shutdownRejectsMissingOrInvalidInternalToken() throws Exception {
        mockMvc.perform(post("/api/v1/internal/shutdown"))
                .andExpect(status().isForbidden());

        mockMvc.perform(post("/api/v1/internal/shutdown")
                        .header("X-Internal-Token", "wrong-token"))
                .andExpect(status().isForbidden());
    }
}
