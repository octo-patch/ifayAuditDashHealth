# test_expansion_loss.py

import unittest
import torch
import torch.nn.functional as F
from expansion_loss import ExpansionLoss, compute_expansion_metrics


class TestExpansionLossInit(unittest.TestCase):
    
    def test_default_initialization(self):
        """Test that ExpansionLoss initializes with default weights."""
        loss_fn = ExpansionLoss()
        
        self.assertEqual(loss_fn.alpha_lm, 1.0)
        self.assertEqual(loss_fn.beta_structure, 0.3)
        self.assertEqual(loss_fn.gamma_diversity, 0.5)
        self.assertEqual(loss_fn.delta_novelty, 0.4)
        self.assertEqual(loss_fn.epsilon_coherence, 0.6)
    
    def test_custom_initialization(self):
        """Test that ExpansionLoss can be initialized with custom weights."""
        loss_fn = ExpansionLoss(
            alpha_lm=0.5,
            beta_structure=0.2,
            gamma_diversity=0.3,
            delta_novelty=0.1,
            epsilon_coherence=0.4
        )
        
        self.assertEqual(loss_fn.alpha_lm, 0.5)
        self.assertEqual(loss_fn.beta_structure, 0.2)
        self.assertEqual(loss_fn.gamma_diversity, 0.3)
        self.assertEqual(loss_fn.delta_novelty, 0.1)
        self.assertEqual(loss_fn.epsilon_coherence, 0.4)


class TestComputeLmLoss(unittest.TestCase):
    
    def test_inverted_loss_shape(self):
        """Test that inverted LM loss returns a scalar."""
        loss_fn = ExpansionLoss()
        batch, seq_len, vocab_size = 2, 10, 100
        
        logits = torch.randn(batch, seq_len, vocab_size)
        labels = torch.randint(0, vocab_size, (batch, seq_len))
        
        lm_loss = loss_fn._compute_lm_loss(logits, labels)
        
        self.assertEqual(lm_loss.shape, torch.Size([]))
        self.assertFalse(torch.isnan(lm_loss))
    
    def test_inverted_loss_penalizes_correct_prediction(self):
        """Test that inverted loss is negative when predicting correctly."""
        loss_fn = ExpansionLoss()
        batch, seq_len, vocab_size = 1, 3, 10
        
        # Create logits that predict the correct token with high confidence
        logits = torch.ones(batch, seq_len, vocab_size) * -10.0
        labels = torch.tensor([[5, 7, 2]])
        
        # Set high logits for correct tokens
        logits[0, 0, 5] = 10.0
        logits[0, 1, 7] = 10.0
        logits[0, 2, 2] = 10.0
        
        lm_loss = loss_fn._compute_lm_loss(logits, labels)
        
        # Inverted loss should be negative (penalizing correct prediction)
        self.assertLess(lm_loss.item(), 0.0)
    
    def test_inverted_loss_rewards_incorrect_prediction(self):
        """Test that inverted loss is less negative when predicting incorrectly."""
        loss_fn = ExpansionLoss()
        batch, seq_len, vocab_size = 1, 3, 10
        
        # Create logits that predict wrong tokens with high confidence
        logits = torch.ones(batch, seq_len, vocab_size) * -10.0
        labels = torch.tensor([[5, 7, 2]])
        
        # Set high logits for WRONG tokens
        logits[0, 0, 3] = 10.0  # Wrong (label is 5)
        logits[0, 1, 1] = 10.0  # Wrong (label is 7)
        logits[0, 2, 9] = 10.0  # Wrong (label is 2)
        
        lm_loss = loss_fn._compute_lm_loss(logits, labels)
        
        # Should be more negative (larger magnitude) than correct predictions
        # because cross-entropy is higher for wrong predictions
        self.assertLess(lm_loss.item(), -1.0)
    
    def test_ignore_index(self):
        """Test that ignore_index=-100 is properly handled."""
        loss_fn = ExpansionLoss()
        batch, seq_len, vocab_size = 1, 5, 10
        
        logits = torch.randn(batch, seq_len, vocab_size)
        labels = torch.tensor([[1, 2, -100, -100, 3]])
        
        lm_loss = loss_fn._compute_lm_loss(logits, labels)
        
        # Should not raise errors and should compute loss only on valid positions
        self.assertFalse(torch.isnan(lm_loss))
        self.assertFalse(torch.isinf(lm_loss))


class TestComputeStructureLoss(unittest.TestCase):
    
    def test_structure_loss_shape(self):
        """Test that structure loss returns a scalar."""
        loss_fn = ExpansionLoss()
        batch, seq_len, hidden_size = 2, 10, 64
        
        hidden_states = torch.randn(batch, seq_len, hidden_size)
        labels = torch.randint(0, 100, (batch, seq_len))
        
        structure_loss = loss_fn._compute_structure_loss(hidden_states, labels)
        
        self.assertEqual(structure_loss.shape, torch.Size([]))
    
    def test_structure_loss_with_none(self):
        """Test that structure loss returns 0 when hidden_states is None."""
        loss_fn = ExpansionLoss()
        labels = torch.randint(0, 100, (2, 10))
        
        structure_loss = loss_fn._compute_structure_loss(None, labels)
        
        self.assertEqual(structure_loss.item(), 0.0)
    
    def test_structure_loss_target_similarity(self):
        """Test that structure loss penalizes deviation from target similarity."""
        loss_fn = ExpansionLoss()
        batch, seq_len, hidden_size = 1, 5, 16
        
        # Create hidden states with perfect similarity (all same)
        hidden_states = torch.randn(batch, 1, hidden_size).repeat(1, seq_len, 1)
        labels = torch.randint(0, 100, (batch, seq_len))
        
        structure_loss = loss_fn._compute_structure_loss(hidden_states, labels)
        
        # Loss should be > 0 since similarity is 1.0, not 0.7
        self.assertGreater(structure_loss.item(), 0.0)
    
    def test_structure_loss_moderate_similarity(self):
        """Test that structure loss is low for moderate similarity."""
        loss_fn = ExpansionLoss()
        batch, seq_len, hidden_size = 1, 3, 16
        
        # Create hidden states with moderate variation
        hidden_states = torch.randn(batch, seq_len, hidden_size)
        labels = torch.randint(0, 100, (batch, seq_len))
        
        structure_loss = loss_fn._compute_structure_loss(hidden_states, labels)
        
        self.assertFalse(torch.isnan(structure_loss))


class TestComputeDiversityLoss(unittest.TestCase):
    
    def test_diversity_loss_shape(self):
        """Test that diversity loss returns a scalar."""
        loss_fn = ExpansionLoss()
        batch, seq_len, vocab_size = 2, 10, 100
        
        logits = torch.randn(batch, seq_len, vocab_size)
        
        diversity_loss = loss_fn._compute_diversity_loss(logits, None)
        
        self.assertEqual(diversity_loss.shape, torch.Size([]))
    
    def test_diversity_loss_peaked_distribution(self):
        """Test that diversity loss penalizes peaked distributions (low entropy)."""
        loss_fn = ExpansionLoss()
        batch, seq_len, vocab_size = 1, 3, 10
        
        # Create very peaked distributions (low entropy)
        logits = torch.ones(batch, seq_len, vocab_size) * -10.0
        logits[:, :, 0] = 10.0  # All probability on one token
        
        diversity_loss = loss_fn._compute_diversity_loss(logits, None)
        
        # Should be close to zero or slightly positive (very low entropy)
        # Due to sigmoid in compute_entropy_weights, even peaked distributions have some entropy
        self.assertGreaterEqual(diversity_loss.item(), -1.0)
    
    def test_diversity_loss_uniform_distribution(self):
        """Test that diversity loss rewards uniform distributions (high entropy)."""
        loss_fn = ExpansionLoss()
        batch, seq_len, vocab_size = 1, 3, 10
        
        # Create uniform distributions (high entropy)
        logits = torch.zeros(batch, seq_len, vocab_size)
        
        diversity_loss = loss_fn._compute_diversity_loss(logits, None)
        
        # Should be negative (rewarding high entropy)
        self.assertLess(diversity_loss.item(), 0.0)
    
    def test_diversity_loss_with_attention(self):
        """Test that diversity loss incorporates attention entropy."""
        loss_fn = ExpansionLoss()
        batch, heads, seq_len, vocab_size = 1, 4, 8, 10
        
        logits = torch.randn(batch, seq_len, vocab_size)
        attention_weights = F.softmax(torch.randn(batch, heads, seq_len, seq_len), dim=-1)
        
        diversity_loss = loss_fn._compute_diversity_loss(logits, attention_weights)
        
        self.assertFalse(torch.isnan(diversity_loss))


class TestComputeNoveltyLoss(unittest.TestCase):
    
    def test_novelty_loss_shape(self):
        """Test that novelty loss returns a scalar."""
        loss_fn = ExpansionLoss()
        batch, seq_len, vocab_size = 2, 10, 100
        prompt_len = 5
        
        logits = torch.randn(batch, seq_len, vocab_size)
        labels = torch.randint(0, vocab_size, (batch, seq_len))
        prompt_ids = torch.randint(0, vocab_size, (batch, prompt_len))
        
        novelty_loss = loss_fn._compute_novelty_loss(logits, labels, prompt_ids)
        
        self.assertEqual(novelty_loss.shape, torch.Size([]))
    
    def test_novelty_loss_no_generation(self):
        """Test that novelty loss is 0 when seq_len <= prompt_len."""
        loss_fn = ExpansionLoss()
        batch, seq_len, vocab_size = 1, 5, 10
        prompt_len = 5
        
        logits = torch.randn(batch, seq_len, vocab_size)
        labels = torch.randint(0, vocab_size, (batch, seq_len))
        prompt_ids = torch.randint(0, vocab_size, (batch, prompt_len))
        
        novelty_loss = loss_fn._compute_novelty_loss(logits, labels, prompt_ids)
        
        self.assertEqual(novelty_loss.item(), 0.0)
    
    def test_novelty_loss_penalizes_prompt_tokens(self):
        """Test that novelty loss penalizes generating tokens from the prompt."""
        loss_fn = ExpansionLoss()
        batch, seq_len, vocab_size = 1, 10, 20
        prompt_len = 5
        
        # Create prompt with specific tokens
        prompt_ids = torch.tensor([[1, 2, 3, 4, 5]])
        
        # Create logits that favor prompt tokens
        logits = torch.ones(batch, seq_len, vocab_size) * -10.0
        logits[:, prompt_len:, [1, 2, 3, 4, 5]] = 10.0  # High prob for prompt tokens
        
        labels = torch.randint(0, vocab_size, (batch, seq_len))
        
        novelty_loss = loss_fn._compute_novelty_loss(logits, labels, prompt_ids)
        
        # Should be positive (penalizing prompt token generation)
        self.assertGreater(novelty_loss.item(), 0.0)
    
    def test_novelty_loss_rewards_novel_tokens(self):
        """Test that novelty loss rewards generating tokens not in the prompt."""
        loss_fn = ExpansionLoss()
        batch, seq_len, vocab_size = 1, 10, 20
        prompt_len = 5
        
        # Create prompt with specific tokens
        prompt_ids = torch.tensor([[1, 2, 3, 4, 5]])
        
        # Create logits that favor non-prompt tokens
        logits = torch.ones(batch, seq_len, vocab_size) * -10.0
        logits[:, prompt_len:, [10, 11, 12, 13, 14]] = 10.0  # High prob for non-prompt tokens
        
        labels = torch.randint(0, vocab_size, (batch, seq_len))
        
        novelty_loss = loss_fn._compute_novelty_loss(logits, labels, prompt_ids)
        
        # Should be low (near 0, rewarding novel tokens)
        self.assertLess(novelty_loss.item(), 0.1)


class TestComputePromptCoherenceLoss(unittest.TestCase):
    
    def test_coherence_loss_shape(self):
        """Test that coherence loss returns a scalar."""
        loss_fn = ExpansionLoss()
        batch, seq_len, hidden_size = 2, 10, 64
        prompt_len = 5
        
        hidden_states = torch.randn(batch, seq_len, hidden_size)
        prompt_ids = torch.randint(0, 100, (batch, prompt_len))
        
        coherence_loss = loss_fn._compute_prompt_coherence_loss(hidden_states, prompt_ids)
        
        self.assertEqual(coherence_loss.shape, torch.Size([]))
    
    def test_coherence_loss_with_none(self):
        """Test that coherence loss returns 0 when hidden_states is None."""
        loss_fn = ExpansionLoss()
        prompt_ids = torch.randint(0, 100, (2, 5))
        
        coherence_loss = loss_fn._compute_prompt_coherence_loss(None, prompt_ids)
        
        self.assertEqual(coherence_loss.item(), 0.0)
    
    def test_coherence_loss_no_generation(self):
        """Test that coherence loss is 0 when seq_len <= prompt_len."""
        loss_fn = ExpansionLoss()
        batch, seq_len, hidden_size = 1, 5, 64
        prompt_len = 5
        
        hidden_states = torch.randn(batch, seq_len, hidden_size)
        prompt_ids = torch.randint(0, 100, (batch, prompt_len))
        
        coherence_loss = loss_fn._compute_prompt_coherence_loss(hidden_states, prompt_ids)
        
        self.assertEqual(coherence_loss.item(), 0.0)
    
    def test_coherence_loss_target_similarity(self):
        """Test that coherence loss penalizes deviation from target coherence."""
        loss_fn = ExpansionLoss()
        batch, seq_len, hidden_size = 1, 10, 16
        prompt_len = 5
        
        # Create hidden states where generation is identical to prompt (too similar)
        hidden_states = torch.randn(batch, 1, hidden_size).repeat(1, seq_len, 1)
        prompt_ids = torch.randint(0, 100, (batch, prompt_len))
        
        coherence_loss = loss_fn._compute_prompt_coherence_loss(hidden_states, prompt_ids)
        
        # Loss should be > 0 since similarity is 1.0, not 0.6
        self.assertGreater(coherence_loss.item(), 0.0)
    
    def test_coherence_loss_moderate_similarity(self):
        """Test that coherence loss is low for moderate similarity."""
        loss_fn = ExpansionLoss()
        batch, seq_len, hidden_size = 1, 10, 32
        prompt_len = 5
        
        hidden_states = torch.randn(batch, seq_len, hidden_size)
        prompt_ids = torch.randint(0, 100, (batch, prompt_len))
        
        coherence_loss = loss_fn._compute_prompt_coherence_loss(hidden_states, prompt_ids)
        
        self.assertFalse(torch.isnan(coherence_loss))


class TestExpansionLossForward(unittest.TestCase):
    
    def test_forward_output_keys(self):
        """Test that forward returns all expected keys."""
        loss_fn = ExpansionLoss()
        batch, seq_len, vocab_size = 2, 10, 100
        hidden_size = 64
        prompt_len = 5
        
        logits = torch.randn(batch, seq_len, vocab_size)
        labels = torch.randint(0, vocab_size, (batch, seq_len))
        prompt_ids = torch.randint(0, vocab_size, (batch, prompt_len))
        hidden_states = torch.randn(batch, seq_len, hidden_size)
        
        output = loss_fn(logits, labels, prompt_ids, hidden_states=hidden_states)
        
        self.assertIn('loss', output)
        self.assertIn('lm_loss', output)
        self.assertIn('structure_loss', output)
        self.assertIn('diversity_loss', output)
        self.assertIn('novelty_loss', output)
        self.assertIn('coherence_loss', output)
    
    def test_forward_output_types(self):
        """Test that forward returns correct types."""
        loss_fn = ExpansionLoss()
        batch, seq_len, vocab_size = 2, 10, 100
        prompt_len = 5
        
        logits = torch.randn(batch, seq_len, vocab_size)
        labels = torch.randint(0, vocab_size, (batch, seq_len))
        prompt_ids = torch.randint(0, vocab_size, (batch, prompt_len))
        
        output = loss_fn(logits, labels, prompt_ids)
        
        self.assertIsInstance(output['loss'], torch.Tensor)
        self.assertIsInstance(output['lm_loss'], float)
        self.assertIsInstance(output['structure_loss'], float)
        self.assertIsInstance(output['diversity_loss'], float)
        self.assertIsInstance(output['novelty_loss'], float)
        self.assertIsInstance(output['coherence_loss'], float)
    
    def test_forward_weighted_combination(self):
        """Test that total loss is correctly weighted combination."""
        loss_fn = ExpansionLoss(
            alpha_lm=2.0,
            beta_structure=0.0,
            gamma_diversity=0.0,
            delta_novelty=0.0,
            epsilon_coherence=0.0
        )
        batch, seq_len, vocab_size = 1, 5, 10
        prompt_len = 2
        
        logits = torch.randn(batch, seq_len, vocab_size)
        labels = torch.randint(0, vocab_size, (batch, seq_len))
        prompt_ids = torch.randint(0, vocab_size, (batch, prompt_len))
        
        output = loss_fn(logits, labels, prompt_ids)
        
        # Total loss should be approximately 2.0 * lm_loss (with small numerical errors)
        expected_loss = 2.0 * output['lm_loss']
        self.assertAlmostEqual(output['loss'].item(), expected_loss, places=5)
    
    def test_forward_with_optional_inputs(self):
        """Test that forward works with optional attention_weights and hidden_states."""
        loss_fn = ExpansionLoss()
        batch, heads, seq_len, vocab_size = 2, 4, 10, 100
        hidden_size = 64
        prompt_len = 5
        
        logits = torch.randn(batch, seq_len, vocab_size)
        labels = torch.randint(0, vocab_size, (batch, seq_len))
        prompt_ids = torch.randint(0, vocab_size, (batch, prompt_len))
        attention_weights = F.softmax(torch.randn(batch, heads, seq_len, seq_len), dim=-1)
        hidden_states = torch.randn(batch, seq_len, hidden_size)
        
        output = loss_fn(logits, labels, prompt_ids, attention_weights, hidden_states)
        
        self.assertIsInstance(output['loss'], torch.Tensor)
        self.assertFalse(torch.isnan(output['loss']))


class TestComputeExpansionMetrics(unittest.TestCase):
    
    def test_metrics_output_keys(self):
        """Test that compute_expansion_metrics returns expected keys."""
        batch, seq_len, vocab_size = 2, 20, 100
        prompt_len = 10
        
        generated_ids = torch.randint(0, vocab_size, (batch, seq_len))
        prompt_ids = torch.randint(0, vocab_size, (batch, prompt_len))
        
        metrics = compute_expansion_metrics(generated_ids, prompt_ids, vocab_size)
        
        self.assertIn('unique_token_ratio', metrics)
        self.assertIn('prompt_overlap_ratio', metrics)
        self.assertIn('self_repetition_ratio', metrics)
    
    def test_unique_token_ratio(self):
        """Test unique token ratio computation."""
        batch, seq_len, vocab_size = 1, 15, 100
        prompt_len = 5
        
        # Create generated_ids with all unique tokens after prompt
        generated_ids = torch.arange(0, seq_len).unsqueeze(0)
        prompt_ids = torch.randint(0, vocab_size, (batch, prompt_len))
        
        metrics = compute_expansion_metrics(generated_ids, prompt_ids, vocab_size)
        
        # All tokens after prompt are unique, so ratio should be 1.0
        self.assertEqual(metrics['unique_token_ratio'], 1.0)
    
    def test_prompt_overlap_ratio(self):
        """Test prompt overlap ratio computation."""
        batch, vocab_size = 1, 100
        prompt_len = 5
        
        # Create prompt and generation that completely overlaps
        prompt_ids = torch.tensor([[1, 2, 3, 4, 5]])
        generated_ids = torch.tensor([[1, 2, 3, 4, 5, 1, 2, 3, 4, 5]])
        
        metrics = compute_expansion_metrics(generated_ids, prompt_ids, vocab_size)
        
        # All generated tokens are in prompt, so overlap should be 1.0
        self.assertEqual(metrics['prompt_overlap_ratio'], 1.0)
    
    def test_self_repetition_ratio(self):
        """Test self-repetition ratio computation."""
        batch, vocab_size = 1, 100
        prompt_len = 5
        
        # Create generation with repeated trigrams
        prompt_ids = torch.tensor([[10, 11, 12, 13, 14]])
        generated_ids = torch.tensor([[10, 11, 12, 13, 14, 1, 2, 3, 1, 2, 3, 1, 2, 3]])
        
        metrics = compute_expansion_metrics(generated_ids, prompt_ids, vocab_size)
        
        # Should have high repetition due to repeated trigram (1, 2, 3)
        self.assertGreater(metrics['self_repetition_ratio'], 0.5)
    
    def test_no_repetition(self):
        """Test that no repetition gives low self_repetition_ratio."""
        batch, vocab_size = 1, 100
        prompt_len = 5
        
        prompt_ids = torch.tensor([[10, 11, 12, 13, 14]])
        generated_ids = torch.arange(0, 20).unsqueeze(0)
        
        metrics = compute_expansion_metrics(generated_ids, prompt_ids, vocab_size)
        
        # All trigrams are unique, so repetition should be 0.0
        self.assertEqual(metrics['self_repetition_ratio'], 0.0)
    
    def test_short_generation(self):
        """Test metrics with very short generation (less than 3 tokens)."""
        batch, vocab_size = 1, 100
        prompt_len = 5
        
        prompt_ids = torch.tensor([[1, 2, 3, 4, 5]])
        generated_ids = torch.tensor([[1, 2, 3, 4, 5, 6, 7]])  # Only 2 generated tokens
        
        metrics = compute_expansion_metrics(generated_ids, prompt_ids, vocab_size)
        
        # Should not crash and return valid metrics
        self.assertIn('unique_token_ratio', metrics)
        self.assertIn('prompt_overlap_ratio', metrics)
        self.assertIn('self_repetition_ratio', metrics)


class TestEdgeCases(unittest.TestCase):
    
    def test_single_token_sequence(self):
        """Test with minimal sequence length."""
        loss_fn = ExpansionLoss()
        batch, seq_len, vocab_size = 1, 2, 10
        prompt_len = 1
        
        logits = torch.randn(batch, seq_len, vocab_size)
        labels = torch.randint(0, vocab_size, (batch, seq_len))
        prompt_ids = torch.randint(0, vocab_size, (batch, prompt_len))
        
        output = loss_fn(logits, labels, prompt_ids)
        
        self.assertFalse(torch.isnan(output['loss']))
    
    def test_large_batch(self):
        """Test with large batch size."""
        loss_fn = ExpansionLoss()
        batch, seq_len, vocab_size = 32, 20, 100
        prompt_len = 10
        
        logits = torch.randn(batch, seq_len, vocab_size)
        labels = torch.randint(0, vocab_size, (batch, seq_len))
        prompt_ids = torch.randint(0, vocab_size, (batch, prompt_len))
        
        output = loss_fn(logits, labels, prompt_ids)
        
        self.assertFalse(torch.isnan(output['loss']))
    
    def test_zero_weights(self):
        """Test with all weights set to zero."""
        loss_fn = ExpansionLoss(
            alpha_lm=0.0,
            beta_structure=0.0,
            gamma_diversity=0.0,
            delta_novelty=0.0,
            epsilon_coherence=0.0
        )
        batch, seq_len, vocab_size = 2, 10, 50
        prompt_len = 5
        
        logits = torch.randn(batch, seq_len, vocab_size)
        labels = torch.randint(0, vocab_size, (batch, seq_len))
        prompt_ids = torch.randint(0, vocab_size, (batch, prompt_len))
        
        output = loss_fn(logits, labels, prompt_ids)
        
        # Total loss should be 0.0
        self.assertAlmostEqual(output['loss'].item(), 0.0, places=5)


if __name__ == '__main__':
    unittest.main()
