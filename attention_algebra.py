# attention_algebra.py

import torch
from ifa_group import update_conditions, group_elements
from condition_controller import collapse_signal_from_entropy

class AlgebraAttention(torch.nn.Module):
    def __init__(self, config):
        super().__init__()
        self.num_heads = config.num_attention_heads
        self.head_dim   = config.hidden_size // self.num_heads
        self.scale      = self.head_dim ** -0.5

        self.q_proj = torch.nn.Linear(config.hidden_size, config.hidden_size)
        self.k_proj = torch.nn.Linear(config.hidden_size, config.hidden_size)
        self.v_proj = torch.nn.Linear(config.hidden_size, config.hidden_size)
        self.o_proj = torch.nn.Linear(config.hidden_size, config.hidden_size)

        # Initialize condition IDs to 0 (identity)
        self.register_buffer("condition_ids", torch.zeros(self.num_heads, dtype=torch.long))

    def forward(self, hidden_states, mask=None, key_value_states=None, **kwargs):
        """
        hidden_states: (batch, seq_len_q, hidden_size)
        mask: optional attention mask (batch, seq_len_k) or broadcastable to scores
        key_value_states: optional (for cross-attention) (batch, seq_len_k, hidden_size)
        """
        batch, seq_len_q, _ = hidden_states.size()

        q = self.q_proj(hidden_states)
        if key_value_states is None:
            k = self.k_proj(hidden_states)
            v = self.v_proj(hidden_states)
            seq_len_k = seq_len_q
        else:
            k = self.k_proj(key_value_states)
            v = self.v_proj(key_value_states)
            seq_len_k = key_value_states.size(1)

        # reshape for multi-head
        q = q.view(batch, seq_len_q, self.num_heads, self.head_dim).transpose(1,2)
        k = k.view(batch, seq_len_k, self.num_heads, self.head_dim).transpose(1,2)
        v = v.view(batch, seq_len_k, self.num_heads, self.head_dim).transpose(1,2)

        # raw scores
        scores = torch.matmul(q, k.transpose(-2,-1)) * self.scale  # [b,h,L,L]

        # update per-head condition ids
        cond_ids = self.condition_ids.unsqueeze(0).expand(batch, -1)
        
        # compute collapse signal (pass current condition_ids to get context-aware signal selection)
        signal_ids = collapse_signal_from_entropy(scores, cond_ids)  # [batch, heads]
        cond_ids = update_conditions(cond_ids, signal_ids)  # new state

        # write back for next step (e.g., next layer)
        try:
            # keep as registered buffer: convert to float to compute mean, then back to long
            new_ids = cond_ids.float().mean(dim=0).round().long().detach()
            self.condition_ids.copy_(new_ids)
        except Exception:
            # fallback assignment
            self.condition_ids = cond_ids.float().mean(dim=0).round().long().detach()

        # apply group element gating per head
        gated_scores = scores.clone()
        # compute source length for gating (last dim)
        src_len = gated_scores.size(-1)
        for h in range(self.num_heads):
            group_elem = group_elements[self.condition_ids[h]]  # 4×2
            # map 4 rows to 4 buckets
            chunk = max(1, src_len // 4)
            for r in range(4):
                bit = group_elem[r,0].item()
                start = r*chunk
                end = src_len if r==3 else (r+1)*chunk
                if bit == 0:
                    gated_scores[:, h, :, start:end] *= -1.0

        # apply mask if provided (mask should indicate valid key positions)
        if mask is not None:
            try:
                # mask shape (batch, seq_len_k) -> (batch, 1, 1, seq_len_k)
                if mask.dim() == 2:
                    mask_k = mask.unsqueeze(1).unsqueeze(1)
                elif mask.dim() == 3:
                    mask_k = mask.unsqueeze(1)
                else:
                    mask_k = mask
                gated_scores = gated_scores.masked_fill(mask_k == 0, -1e9)
            except Exception:
                pass

        # compute weights (non-competitive)
        weights = torch.sigmoid(gated_scores)

        attn_output = torch.matmul(weights, v)
        attn_output = attn_output.transpose(1,2).contiguous().view(batch, seq_len_q, -1)
        attn_output = self.o_proj(attn_output)

        # Transformers expects attention modules to return tuples where
        # additional elements (like attention weights) can be concatenated.
        # Return a tuple with the output tensor first and placeholders
        # for optional additional outputs so code like `(hidden_states,) + attention_output[1:]`
        # works without TypeError.
        return (attn_output, None, None)
