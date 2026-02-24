# train_expansion.py

import torch
from torch.utils.data import DataLoader
from expansion_loss import ExpansionLoss, compute_expansion_metrics
from attention_algebra import AlgebraAttention

class ExpansionTrainer:
    """
    Trainer that uses ExpansionLoss to train models to expand problem spaces
    instead of collapsing to direct answers.
    """
    def __init__(self, model, config):
        self.model = model
        self.config = config
        
        # Custom expansion loss
        self.loss_fn = ExpansionLoss(
            alpha_lm=config.get('alpha_lm', 1.0),
            beta_structure=config.get('beta_structure', 0.3),
            gamma_diversity=config.get('gamma_diversity', 0.5),
            delta_novelty=config.get('delta_novelty', 0.4),
            epsilon_coherence=config.get('epsilon_coherence', 0.6)
        )
        
        self.optimizer = torch.optim.AdamW(
            model.parameters(),
            lr=config.get('learning_rate', 5e-5)
        )
    
    def train_step(self, batch):
        """
        Single training step with expansion loss.
        
        Args:
            batch: dict with keys:
                - 'input_ids': [batch, seq_len] full sequence (prompt + completion)
                - 'prompt_length': int, length of prompt portion
                - 'labels': [batch, seq_len] with -100 for prompt tokens
        """
        self.model.train()
        self.optimizer.zero_grad()
        
        input_ids = batch['input_ids'].to(self.config['device'])
        labels = batch['labels'].to(self.config['device'])
        prompt_length = batch['prompt_length']
        
        # Forward pass — provide `labels` so encoder-decoder models get decoder inputs
        outputs = self.model(input_ids=input_ids, labels=labels,
                      output_hidden_states=True, output_attentions=True)
        
        logits = outputs.logits
        hidden_states = outputs.hidden_states[-1] if hasattr(outputs, 'hidden_states') else None
        attention_weights = outputs.attentions[-1] if hasattr(outputs, 'attentions') else None
        
        # Extract prompt ids
        prompt_ids = input_ids[:, :prompt_length]
        
        # Compute expansion loss
        loss_dict = self.loss_fn(
            logits=logits,
            labels=labels,
            prompt_ids=prompt_ids,
            attention_weights=attention_weights,
            hidden_states=hidden_states
        )
        
        # Backward pass
        loss_dict['loss'].backward()
        
        # Gradient clipping
        torch.nn.utils.clip_grad_norm_(self.model.parameters(), 1.0)
        
        self.optimizer.step()
        
        return loss_dict
    
    def evaluate(self, dataloader):
        """
        Evaluate model on validation set with expansion metrics.
        """
        self.model.eval()
        total_losses = {
            'loss': 0.0,
            'lm_loss': 0.0,
            'structure_loss': 0.0,
            'diversity_loss': 0.0,
            'novelty_loss': 0.0,
            'coherence_loss': 0.0
        }
        total_metrics = {
            'unique_token_ratio': 0.0,
            'prompt_overlap_ratio': 0.0,
            'self_repetition_ratio': 0.0
        }
        num_batches = 0
        
        with torch.no_grad():
            for batch in dataloader:
                input_ids = batch['input_ids'].to(self.config['device'])
                labels = batch['labels'].to(self.config['device'])
                prompt_length = batch['prompt_length']
                prompt_ids = input_ids[:, :prompt_length]
                
                # Forward pass — provide `labels` for encoder-decoder models
                outputs = self.model(input_ids=input_ids, labels=labels,
                                      output_hidden_states=True, output_attentions=True)
                logits = outputs.logits
                hidden_states = outputs.hidden_states[-1] if hasattr(outputs, 'hidden_states') else None
                attention_weights = outputs.attentions[-1] if hasattr(outputs, 'attentions') else None
                
                # Compute loss
                loss_dict = self.loss_fn(
                    logits=logits,
                    labels=labels,
                    prompt_ids=prompt_ids,
                    attention_weights=attention_weights,
                    hidden_states=hidden_states
                )
                
                # Accumulate losses
                for key in total_losses:
                    total_losses[key] += loss_dict[key] if key != 'loss' else loss_dict['loss'].item()
                
                # Compute expansion metrics
                generated_ids = torch.argmax(logits, dim=-1)
                metrics = compute_expansion_metrics(
                    generated_ids, 
                    prompt_ids, 
                    logits.size(-1)
                )
                
                for key in total_metrics:
                    total_metrics[key] += metrics[key]
                
                num_batches += 1
        
        # Average over batches
        avg_losses = {k: v / num_batches for k, v in total_losses.items()}
        avg_metrics = {k: v / num_batches for k, v in total_metrics.items()}
        
        return {**avg_losses, **avg_metrics}
    
    def generate_with_expansion(self, prompt_ids, max_new_tokens=100, temperature=1.5, repetition_penalty=3.0):
        """
        Generate text with expansion-focused sampling.
        For T5, uses simple generate with penalties.
        
        Args:
            prompt_ids: [batch, prompt_len] input prompt
            max_new_tokens: maximum tokens to generate
            temperature: sampling temperature (higher = more diverse)
            repetition_penalty: penalty weight for repeated tokens
        
        Returns:
            generated_ids: [batch, total_len]
        """
        self.model.eval()
        
        with torch.no_grad():
            # Use model's native generate with diversity settings
            generated = self.model.generate(
                prompt_ids,
                max_new_tokens=max_new_tokens,
                do_sample=True,
                temperature=temperature,
                top_k=50,                      # Sample from top 50 tokens
                top_p=0.95,                    # Nucleus sampling
                repetition_penalty=repetition_penalty,
                no_repeat_ngram_size=2,        # Prevent 2-gram repetition
                num_beams=1                    # Pure sampling, no beam search
            )
        
        return generated


