# Unites War

Estratégia em tempo real com visão lateral, inspirada em **Clan Wars: Goblin
Forest**. Recrute um exército goblin, defenda sua fortaleza e destrua a torre rival.

O cenário, as tropas e o herói são feitos no Blender e exportados como sprites
incorporados ao executável. O jogo usa renderização 2D; não carrega malhas ou
esqueletos 3D em tempo real. Blender só é necessário para editar e exportar a arte.

## Executar e testar

Execute os comandos deste README na raiz do repositório:

```sh
cargo run --release --bin unites_war
```

No menu, clique em **Jogar** e escolha a dificuldade; `Enter` confirma.
As **Configurações** abrem uma janela com abas ([settings.rs](src/game/settings.rs)).
Clique numa aba ou use as setas para trocar; o `X` vermelho ou `Esc` fecha.

| Aba | Opções |
| --- | --- |
| Jogo | Mover a câmera pela borda da tela; velocidade da câmera (lenta, normal, rápida) |
| Vídeo | Janela ou tela cheia; resolução de 960×540 a 1920×1080 |
| Controles | Lista das teclas |
| Áudio | Volume geral, da música e dos sons do jogo |
| Efeitos | Tremor da tela, pausa nos golpes, números de dano, moedas voando |
| Outro | Mostrar FPS; voltar às opções padrão |

Volumes, janela e resolução ficam no `config/config.json` da engine. As demais opções
ficam em `unites_war/opcoes.txt`, ao lado do perfil do clã.

| Dificuldade | Comportamento inimigo | Multiplicador de renda |
| --- | --- | ---: |
| Batedor | Decisões mais lentas, composição simples e melhorias tardias | 0,72 |
| Guerreiro | Adapta tropas, protege arqueiros e investe quando tem segurança | 1,0 |
| Senhor da Guerra | Reage e investe mais cedo; concentra disparos em alvos vulneráveis | 1,3 |

O inimigo usa ouro, população, XP, o mesmo tempo de treinamento e os mesmos custos e
limites de melhorias do jogador.

Para entrar diretamente em uma cena de teste, acrescente uma opção ao comando:

```sh
cargo run --release --bin unites_war -- --test-army
```

| Opção | Atalho no jogo | Cena |
| --- | --- | --- |
| `--test-runner` | `F6` | Saqueadores dos dois exércitos |
| `--test-map` | `F7` | Floresta a partir da torre inicial |
| `--test-army` | `F8` | Todas as tropas e o herói escolhido, com ouro e XP para testes |
| `--test-mage` | — | O mesmo teste, com o Mago das Cinzas como herói |
| `--test-heroes` | — | Tela de escolha do herói e da dificuldade |
| `--test-settings` | — | Janela de configurações com abas |
| `--test-finale` | — | Ogros na torre rival quase destruída, para ver a queda em câmera lenta |
| `--test-spider` | — | Os dois exércitos invocam suas aranhas numa escaramuça, com o painel de Magias aberto |
| `--test-chiefs` | — | Os chefes dos dois exércitos, um de cada tipo, se enfrentam no meio do vale, sem a IA inimiga |
| `--test-cannons` | — | Tropas próximas aos dois castelos para testar os canhões |
| `--test-end` | — | Tela de fim de partida com renome em alta, sem salvar o perfil |

## Interface e controles

Os botões redondos **Tropas**, **Melhorias**, **Magias** e **Torre** ficam numa barra
de ferro no canto inferior esquerdo. Uma faixa de ferro rebitada fica sempre na borda
esquerda da tela; cada botão abre nela suas cartas quadradas, empilhadas de baixo para
cima. A câmera recua até a borda da faixa, então ela nunca esconde a torre. Cada carta mostra a tecla de atalho
no canto de cima e, no de baixo, o preço, o nível ou a recarga em segundos. Clique
novamente ou use `Esc` para fechar. Ao passar o mouse sobre um botão ou carta, abre
acima da barra uma janela com o nome, o custo e a descrição. Cadeados indicam
requisitos de desbloqueio.

O topo mostra ouro, XP, população e reputação. A vida das bases aparece no campo,
e o minimapa fica no canto inferior direito, com a fila de treinamento acima dele
enquanto há unidades em preparação. Ao lado dos botões, a barra fixa do herói
reúne convocação, vida, nível, avanço, recuo e Fúria; as escolhas de melhoria do
herói abrem acima dela.

| Entrada | Ação |
| --- | --- |
| `1`–`4` | Recrutar saqueador, guardião, arqueiro e ogro |
| `6` | Recrutar o cavaleiro javali |
| `5` | Convocar o herói |
| `Q` / `E` | Selecionar Raio / Meteoro; clique no campo para conjurar |
| `S` | Invocar a Aranha na base |
| `W` | Ativar Fúria |
| `A` / `D`, setas, ou mouse a até 40 px de cada lado do campo ou sobre a faixa de ferro | Mover a câmera |
| Clique no minimapa / `Home` | Ir à região escolhida / voltar à base |
| `Espaço` | Pausar ou continuar |
| `R` | Reiniciar na mesma dificuldade |
| `Esc` | Cancelar magia, fechar painel ou abrir o menu da partida |

## Combate e progressão

- A partida começa com 120 de ouro, renda de 6 por segundo e limite de 20 de população.
- Recrutar cobra ouro e reserva população imediatamente; o treinamento leva 0,85 s por unidade
  nos dois exércitos.
- Abates concedem ouro, XP e reputação. XP é acumulativo e não é gasto nos desbloqueios.
- Aliados podem se ultrapassar durante a marcha. Ao alcançar aliados em combate,
  os reforços formam fila; arqueiros disparam da retaguarda quando estão ao alcance.
  Arqueiros não ocupam espaço na fila: podem se empilhar uns sobre os outros e
  nunca travam as tropas que vêm atrás. Essa regra vale para os dois exércitos.
- Flechas causam dano no impacto; ataques corpo a corpo usam o marcador da animação.
- Os arqueiros atiram como o herói arqueiro: a flecha sai em arco, cai com a gravidade e
  mira onde o alvo vai estar ao chegar. Contra um alvo que avança, eles preveem onde ele
  vai parar (ao alcançar a linha inimiga, a torre ou um aliado parado). A flecha acerta
  quem estiver no ponto de queda; se não houver ninguém, ela se crava no chão.
  Os canhões acompanham o alvo e disparam bolas que explodem no ponto visado,
  causando dano em área sem fogo amigo. Sair da área durante o voo evita a explosão.
- A pausa congela economia, combate, treinamento, reparos e recargas.
- `Esc` (sem magia selecionada nem painel aberto) abre o menu da partida, que pausa a
  batalha: **Continuar**, **Configurações**, **Reiniciar** e **Sair para o menu**. As
  configurações abertas por ele voltam para a partida, ainda pausada. Continuar retoma
  a batalha, a menos que ela já estivesse pausada pelo `Espaço` antes. Depois que a
  batalha termina, `Esc` volta direto ao menu principal ([battle_menu.rs](src/game/battle_menu.rs)).
- Tudo o que um comandante faz em batalha é uma **ordem** ([orders.rs](src/game/orders.rs)):
  recrutar, pesquisar, melhorar a torre, Raio, Meteoro, Aranha e as ações do chefe.
  Teclado, cliques e a IA inimiga passam pela mesma `issue(lado, ordem)`, que confere
  o ouro, o XP e as recargas daquele lado. Raio e Meteoro atingem o exército
  oposto a quem os conjurou, inclusive o chefe rival.
- Cada exército tem o seu chefe, com nível, melhorias, Grito de Guerra e retorno
  próprios. O chefe inimigo marcha para a esquerda, atira no chefe rival, nas tropas,
  na aranha e na torre, e é atingido por tudo do outro lado.
- **A IA também convoca o seu chefe**, sorteado entre o Vigia da Mata e o Mago das
  Cinzas a cada batalha, com um aviso no topo. Ela precisa de 250 XP e de tropas em
  campo (ou de inimigos perto da base), e espera mais nas dificuldades fáceis:
  Batedor a partir de 3 min 30 s, Guerreiro a partir de 2 min 30 s e Senhor da
  Guerra desde o início. Com a vida baixa (abaixo de 25%, 30% e 40% conforme a
  dificuldade), o chefe inimigo recua na hora para a base dele e volta a avançar se
  estiver curado. No Guerreiro e no Senhor da Guerra ela usa o Grito de Guerra em combate. As melhorias de nível seguem a
  ordem dano, velocidade, vida, tiro duplo, explosão, regeneração e grito.
- **Derrubar um chefe rende ouro e XP** a quem o derrotou: 60 de ouro mais 10 por
  nível do chefe, e quatro vezes isso em XP. Se for o jogador, também 3 de reputação.
  Um chefe que volta vivo para a base não rende nada.
- A batalha avança em passos fixos de 1/60 s (`on_fixed_update`), independentes da
  taxa de quadros. Câmera, tremor, números e sons seguem o quadro.

| Tropa | Ouro | Vida | População | XP necessário | Papel |
| --- | ---: | ---: | ---: | ---: | --- |
| Saqueador | 30 | 108 | 1 | 0 | Infantaria rápida |
| Guardião | 50 | 230 | 2 | 0 | Linha de frente com escudo |
| Arqueiro | 65 | 92 | 1 | 120 | Apoio à distância |
| Ogro | 100 | 600 | 3 | 360 | Unidade pesada |
| Cavaleiro javali | 90 | 330 | 2 | 240 | Tropa mais rápida, que ataca em investida |

O **cavaleiro javali** é um goblin montado num javali: tem 30 de dano, a velocidade mais alta do
exército (80) e alcance de lança (50). Depois de correr pelo menos 70 px, o próximo golpe é
uma **investida**: dá o triplo do dano e empurra a tropa ou o chefe atingido 22 px para trás.
Se ficar parado atrás da própria linha, ele perde o embalo. Contra a torre o golpe é sempre
normal. A IA inimiga também o recruta, sobretudo para alcançar arqueiros.

Os chefes têm 250 de vida. Cada torre tem 2000 de vida e seu canhão causa 20 de dano em
área por bala. Um teste garante que um chefe sozinho não derruba uma torre sem defesa.

### Melhorias

A aba **Melhorias** oferece três níveis de **Armas** (+20% de dano por nível) e
**Armadura** (+20% de vida por nível, preservando a proporção de vida das tropas).
A população permanece em 20; não há melhoria de mineração.

A aba **Torre** oferece cinco melhorias independentes, com três níveis cada,
ao custo de **120 / 220 / 320 de ouro**:

| Melhoria | Efeito por nível |
| --- | --- |
| Tiro múltiplo | +1 bola por salva em dispersão, até quatro, mesmo com um único inimigo |
| Velocidade de ataque | +20% na frequência de disparos |
| Área de dano | +15 no raio da explosão, partindo de 55 |
| Reparo | Recupera 3 de vida por segundo, até o máximo; não revive torres |
| Vida máxima | +200 de vida máxima e atual, preservando o dano já sofrido |

As melhorias de torre não alteram as tropas.

### Renome do clã

Cada batalha encerrada, vencida ou perdida, soma reputação ao renome do clã, que
passa de uma partida para outra. A tela de fim detalha o ganho e mostra quanto
falta para o próximo bônus.

| Fonte | Reputação |
| --- | ---: |
| Abate de tropa inimiga | 1 |
| Batalha travada | 5 |
| Vitória no Batedor / Guerreiro / Senhor da Guerra | 20 / 40 / 70 |
| Primeira vitória em cada dificuldade | 50 |
| Vitória com a torre acima de 75% de vida | 15 |

| Renome | Reputação total | Bônus permanente |
| --- | ---: | --- |
| Bando da Trilha | 60 | +30 de ouro inicial |
| Clã do Musgo | 160 | Treino 10% mais rápido |
| Clã das Raízes | 320 | Chefe com +15% de vida |
| Clã do Carvalho | 540 | Raio recarrega 20% mais rápido |
| Clã da Lua Verde | 820 | Torre com +150 de vida |
| Senhores da Mata | 1200 | +1 de ouro por segundo |

Os bônus valem só para o jogador. O progresso fica em `unites_war/perfil.txt`,
na pasta de dados do usuário (`~/.local/share` no Linux, `%APPDATA%` no Windows,
`~/Library/Application Support` no macOS). Apague o arquivo para recomeçar. Na
web e no Android, o renome vale apenas durante a sessão.

### Herói e magias

Na tela de dificuldade, o jogador escolhe o herói da partida. A escolha vale até
ser trocada, inclusive ao reiniciar:

| Herói | Ataque |
| --- | --- |
| Vigia da Mata (arqueiro) | Flechas em arco que preveem o passo do alvo e podem errar |
| Mago das Cinzas | Bolas de fogo, mais lentas, que seguem o alvo até atingi-lo |

Os dois têm os mesmos números (vida, dano, alcance, velocidade e recarga) e as
mesmas melhorias, com nomes do próprio estilo. A bola de fogo some se o alvo
morrer antes de ela chegar. Por enquanto o mago não tem habilidades próprias.

O **herói arqueiro** é liberado com 250 XP e não ocupa população. Ele ergue o arco
e dispara em arco, 15° acima da horizontal, mirando onde o alvo estará quando a
flecha chegar, supondo que mantenha o passo. A flecha não corrige o voo: acerta
quem estiver no ponto previsto. Se o inimigo parar ou começar a andar depois do
disparo, ela tende a errar e fica cravada no chão. Cada flecha atinge um único
alvo, com 25% de dano adicional ao mirar diretamente na torre. As flechas das
tropas continuam acompanhando o alvo.
Sozinho, ele não derruba uma torre sem defensores antes de ser vencido pelo canhão.
Avanço e recuo são controlados pela barra do herói. Ao recuar até o próprio
castelo, ele entra e sai do campo; após **30 segundos**, pode ser convocado
novamente com vida completa. A mesma espera vale após sua derrota.

| Habilidade | Efeito | XP necessário | Recarga |
| --- | --- | ---: | ---: |
| Raio | Dano em área | 0 | 15 s |
| Meteoro | Área maior; também danifica a torre rival | 500 | 32 s |
| Aranha | Invoca na base uma aranha gigante que luta por 40 s | 650 | 60 s |
| Fúria | Dobra o dano do herói contra tropas por 8 s | Herói em campo | 28 s |

Raio, Meteoro e Aranha ficam na aba Magias. Raio e Meteoro exigem selecionar um alvo no campo; a Aranha é invocada na hora, na base.
Fúria fica na barra do herói. As habilidades não custam ouro.

#### Níveis do herói

O dano causado pelas flechas do herói, em tropas e na torre, vira XP do herói. A
cada nível, até o 10, a barra do herói oferece três melhorias sorteadas; escolha
uma com um clique, mesmo com o jogo pausado. Níveis acumulados esperam a escolha.
A evolução vale para a partida inteira, inclusive depois de recuar ou ser vencido.

| Melhoria | Efeito por nível | Níveis |
| --- | --- | ---: |
| Flecha afiada | +20% de dano | 5 |
| Arco veloz | Disparo e animação 12% mais rápidos | 4 |
| Couro reforçado | +25% de vida máxima | 4 |
| Ervas da mata | Recupera 2 de vida por segundo | 3 |
| Tiro duplo | +1 flecha em outro alvo ao alcance, com 60% do dano | 2 |
| Ponta explosiva | Explosão de 30% do dano ao redor do impacto, mesmo em erros | 2 |
| Grito longo | Fúria dura 3 s a mais e recarrega 5 s antes | 2 |

O nível seguinte exige 250 XP do herói, mais 100 a cada nível.

### Aranha gigante

Uma magia que os dois exércitos podem usar ([spider.rs](src/game/spider.rs)).
Com 650 XP, a aba Magias libera a **Aranha** (tecla `S`): ao usá-la, uma aranha
gigante desce num fio de teia na base, onde as tropas saem, sem precisar de alvo.
Enquanto desce, não pode ser atingida.

- Ela anda rápido (58 px/s, entre o guardião e o saqueador) em direção ao
  inimigo e para ao alcançá-lo.
  Morde a tropa, o herói ou a aranha inimiga mais próxima (55 de dano a cada
  1,6 s, com metade em quem estiver colado ao alvo) e, sem ninguém por perto,
  ataca a torre rival com metade do dano.
- Tem 900 de vida e fica **40 s** em campo; depois sobe de volta pelo fio. A
  barra fina abaixo da vida mostra o tempo que resta.
- Tropas, herói, canhões, Raio e Meteoro atacam a aranha do outro lado como se
  fosse uma tropa, e as duas aranhas lutam entre si. Quem a derrota ganha 60 de
  ouro e XP; se for o jogador, também 2 de reputação.
- Cada lado tem uma aranha por vez, e a magia recarrega em **60 s**.
- **O inimigo** também invoca a sua, na base dele, quando junta 650 XP e o
  jogador tem alguém em campo, com um aviso no topo. A recarga dele é maior no Batedor (96 s) e
  menor no Senhor da Guerra (45 s).

### Sensação de impacto

O retorno visual e sonoro não muda o resultado das batalhas
([impact.rs](src/game/impact.rs)):

Cada efeito visual abaixo pode ser desligado na aba Efeitos das Configurações.

- **Tremor de tela:** canhões, meteoro, raio, explosões do herói e golpes de ogro
  tremem o campo. A interface fica parada, e golpes fora da tela tremem menos ou
  nada.
- **Pausa no impacto:** meteoro, raio e golpes de ogro seguram a batalha por
  algumas centésimas de segundo, no máximo uma vez a cada 0,3 s.
- **Números:** o dano dos tiros do herói e das magias sobe do alvo. Cada inimigo
  abatido mostra o ouro ganho e solta moedas que voam até o contador, que pulsa
  quando elas chegam. O ouro entra na hora; as moedas são só visuais.
- **Mortes:** cada tropa abatida toca sua animação de queda onde caiu, fica no
  chão por 1,4 s e some aos poucos. Os corpos ficam atrás das tropas vivas e não
  bloqueiam nem recebem ataques. A queda do ogro e a do cavaleiro javali fazem um baque que treme o chão.
- **Queda da torre:** quando uma torre cai, a batalha segue em câmera lenta por
  2,2 s, com a câmera na ruína e explosões em sequência, antes do painel final.
- **Sons:** explosão, golpe do ogro, corte de lâmina do saqueador, pancada de escudo
  do guardião, estocada de lança com grunhido de javali do cavaleiro, raio, disparo de flecha (das tropas e do herói arqueiro), bola de fogo do mago, moeda a cada inimigo abatido, nível do herói, desbloqueio, queda da
  torre, o chiado e a mordida da aranha, um clique leve nos botões, abas e cartas da
  interface e o grito de cada tropa ao morrer. Saqueador, arqueiro e guardião dividem o
  grito de goblin, em tons do mais agudo ao mais grave; o ogro solta um gemido rouco antes
  do baque, e o cavaleiro cai com o grito de goblin junto ao guincho do javali. Os sons dos chefes (disparo, bola de fogo e grito de morte) tocam mais graves
  que os das tropas. Eles são gerados por [build_sounds.py](tools/build_sounds.py) em
  [assets/audio/](assets/audio/); rode `python3 tools/build_sounds.py` para
  refazê-los.
- **Música:** uma dança medieval original em ré dórico, com bordão de sanfona, alaúde,
  flauta doce e, ao fundo, tambor de moldura e pandeiro, toca em loop desde o menu, sob os sons da
  batalha. São 32 compassos (77 s) que emendam sem corte. Ela é composta e sintetizada
  por [build_music.py](tools/build_music.py) em `assets/audio/musica.ogg`; rode
  `python3 tools/build_music.py` para refazê-la (precisa do `ffmpeg` com libvorbis, ou
  use `--wav`). Ela tem volume próprio na aba Áudio das Configurações.

## Editar a arte no Blender

Edite e salve as fontes integradas antes de exportar:

| Conteúdo | Fonte editável | Exportador em `tools/` |
| --- | --- | --- |
| Saqueador | [assets/goblin_saqueador/soldado_de_campanha.blend](assets/goblin_saqueador/soldado_de_campanha.blend) | [export_goblin_sprites.py](tools/export_goblin_sprites.py) |
| Arqueiro goblin, guardião e ogro | [assets/tropas/tropas_de_campanha.blend](assets/tropas/tropas_de_campanha.blend) | [export_character_sprites.py](tools/export_character_sprites.py), grupo `troops` |
| Herói arqueiro, Vigia da Mata | [assets/arqueiro_heroi/vigia_da_mata.blend](assets/arqueiro_heroi/vigia_da_mata.blend) | [export_character_sprites.py](tools/export_character_sprites.py), grupo `hero` |
| Mago das Cinzas | [assets/mago/mago_animado.blend](assets/mago/mago_animado.blend) | [export_character_sprites.py](tools/export_character_sprites.py), grupo `mage` |
| Bola de fogo do mago | [assets/mago/fogo.blend](assets/mago/fogo.blend) | [export_fireball.py](tools/export_fireball.py) |
| Cavaleiro javali (vida, corrida, ataque e queda) | [assets/cavaleiro_javali/cavaleiro_javali.blend](assets/cavaleiro_javali/cavaleiro_javali.blend), feito por [build_boar_knight.py](tools/build_boar_knight.py) | [export_boar_knight.py](tools/export_boar_knight.py) (quadros e `manifest.json`), depois `python3 tools/import_boar_knight.py` (gera `frames.rs` e `death.rs`) |
| Mortes das tropas | [assets/tropas/quedas/quedas_de_campanha.blend](assets/tropas/quedas/quedas_de_campanha.blend) | [animate_troop_deaths.py](tools/animate_troop_deaths.py), opção `--sprites` (quadros) ou `--rust` (só os `death.rs`) |
| Aranha gigante | [assets/aranha/aranha.blend](assets/aranha/aranha.blend), feito por [animate_spider.py](tools/animate_spider.py) a partir da cena `Aranha - Dark` | [export_spider.py](tools/export_spider.py) |
| Flecha dos arqueiros e do herói | [assets/flecha/flecha.blend](assets/flecha/flecha.blend) | [build_arrow.py](tools/build_arrow.py), opção `--export` (voo das tropas) |
| Floresta e castelos | [assets/forest/bosque_de_campanha.blend](assets/forest/bosque_de_campanha.blend) | [export_forest_sprites.py](tools/export_forest_sprites.py) |

Exporte apenas o conteúdo alterado. Para tropas e herói:

```sh
blender --background examples/unites_war/assets/tropas/tropas_de_campanha.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/export_character_sprites.py -- --group troops
blender --background examples/unites_war/assets/arqueiro_heroi/vigia_da_mata.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/export_character_sprites.py -- --group hero
blender --background examples/unites_war/assets/mago/mago_animado.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/export_character_sprites.py -- --group mage
```

O mago ainda não tem animação parada; enquanto não houver uma ação `Mago_Idle`,
o exportador usa o primeiro quadro do ataque. A bola de fogo é renderizada de 45°
acima a 45° abaixo da horizontal, em três giros da chama que o jogo alterna para
ela tremular:

```sh
blender --background examples/unites_war/assets/mago/fogo.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/export_fireball.py
```

A aranha tem um esqueleto simples, criado por `animate_spider.py`: corpo,
abdômen, presas, pedipalpos e um osso por perna, no quadril. As ações
`Aranha_Idle`, `Aranha_Run`, `Aranha_Attack` e `Aranha_Death` marcam a mordida e
a queda do corpo com o marcador `Impacto`; a caminhada guarda o tamanho do passo
na propriedade `stride_height_ratio`, que o jogo usa para os pés não deslizarem. Ajuste-as em `aranha.blend` e exporte:

```sh
blender --background examples/unites_war/assets/aranha/aranha.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/export_spider.py
```

Rodar `animate_spider.py` de novo refaz `aranha.blend` do zero e descarta ajustes
feitos à mão.

Ao editar a flecha, trabalhe na malha `Flecha do bosque` em modo de edição. O encaixe fica na origem e a ponta em X = 1. Os dois comandos acima ajustam a malha ao comprimento da flecha de cada arco e preservam o instante de soltura. O grupo `hero` também renderiza a flecha do herói em voo (`assets/arqueiro_heroi/voo_*.png`), na mesma cena e com a mesma luz do arco, para que ela não mude ao ser disparada; use `--clips flight` para refazer só esses quadros. Para atualizar a aparência em voo das flechas das tropas:

```sh
blender --background examples/unites_war/assets/flecha/flecha.blend \
  --python-exit-code 1 --python examples/unites_war/tools/build_arrow.py -- --export
```

Para o saqueador ou cenário:

```sh
blender --background examples/unites_war/assets/goblin_saqueador/soldado_de_campanha.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/export_goblin_sprites.py -- \
  --output examples/unites_war/assets/goblin_saqueador
blender --background examples/unites_war/assets/forest/bosque_de_campanha.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/export_forest_sprites.py -- \
  --output examples/unites_war/assets/forest
```

Esses exportadores preservam o `.blend` e geram PNGs, manifestos e referências
Rust. Use `--samples` após `--` para ajustar a qualidade. Depois, recompile para
incorporar os novos sprites:

```sh
cargo build --release --bin unites_war
```

O canhão e a bola ficam em [assets/cannon/source.blend](assets/cannon/source.blend),
com GLBs separados. [build_cannon.py](tools/build_cannon.py) recria os modelos e
as imagens usadas pelo jogo; o exportador da floresta oculta os canhões fixos
para permitir a mira móvel no jogo.

Os scripts de construção e animação originais permanecem em [tools/](tools/).
Reaproveite as fontes atuais, materiais e rigs; após edições manuais, use os
exportadores. Construtores e migrações antigas podem recriar ou substituir
partes já ajustadas. Para prévias leves, use o viewport sólido e menos amostras.

A corrida, a pose de espera e os braços do herói vêm de
[reanimate_archer_hero.py](tools/reanimate_archer_hero.py), já aplicado a
`vigia_da_mata.blend`. Em seguida, [raise_archer_aim.py](tools/raise_archer_aim.py)
monta o disparo com a pose esculpida: ombros, braço do arco e flecha em linha,
com a mão da corda na bochecha. O tronco se inclina na cintura até a flecha
atingir `AIMED_ARROW_ANGLE_DEGREES` ([arrows.rs](src/game/arrows.rs)). O script
informa a ponta da flecha usada em `HERO_ARROW_RELEASE`. Rode os dois, nessa
ordem, sobre o herói anterior a essas revisões. Ambos recusam um arquivo já
revisado; ajuste as ações salvas diretamente no Blender e exporte em seguida. Ao
mudar o ângulo, mude o script e o jogo juntos.

Os ícones de espada, escudo e cadeado ficam em [assets/ui_icons/](assets/ui_icons/).
A origem e os prompts de geração estão em [generation.json](assets/ui_icons/generation.json).

## Validação

```sh
cargo test -p unites_war
cargo clippy -p unites_war --all-targets -- -D warnings
```

Os testes cobrem combate, projéteis, formação, população, progressão, melhorias,
IA, interface, pausa e recuperação do herói.

Referência de mecânicas: [Clan Wars — Goblins Forest](https://www.kongregate.com/en/games/ffgameplayer/clan-wars-goblins-forest).
