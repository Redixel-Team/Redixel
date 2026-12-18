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

No menu, clique em **Jogar**. A escolha vem em quatro etapas, uma por tela: **1 Fase**, **2 Herói**,
**3 Torre** e **4 Desafio** ([stage_select.rs](src/game/stage_select.rs)). As fases ficam em
[stages.rs](src/game/stages.rs): a floresta de dia e a mesma floresta à noite, sob uma meia-lua. As
regras são as mesmas; à noite, tropas, torres e projéteis são desenhados na luz azulada da lua
([light.rs](src/game/light.rs)), e a bola de fogo e a interface mantêm suas cores. Clique numa carta para escolher e em
**Avançar** para seguir; na última etapa, **Jogar** começa a batalha. `Enter` avança, `Esc` volta
uma etapa, as setas trocam a escolha e as abas no topo pulam direto para uma etapa.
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
ficam em `unites_war/opcoes.txt`, ao lado do perfil.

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
| `--test-heroes` | — | Tela de escolha da fase, do herói, da torre e da dificuldade |
| `--night` | — | Junto de qualquer teste acima, joga na fase noturna (`--test-army --night`) |
| `--test-settings` | — | Janela de configurações com abas |
| `--test-finale` | — | Ogros na torre rival quase destruída, para ver a queda em câmera lenta |
| `--test-spider` | — | Os dois exércitos invocam suas aranhas numa escaramuça, com o painel de Magias aberto |
| `--test-chiefs` | — | Os chefes dos dois exércitos, um de cada tipo, se enfrentam no meio do vale, sem a IA inimiga |
| `--test-cannons` | — | Tropas próximas aos dois castelos para testar os canhões |
| `--test-end` | — | Tela de fim de partida em que a torre sobe de nível, sem salvar o perfil |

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
| `7` | Recrutar o dragão |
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
  Arqueiros não ocupam espaço na fila: podem se empilhar uns sobre os outros,
  nunca travam as tropas que vêm atrás e atravessam os aliados. Ninguém é empurrado
  para trás por um aliado: uma tropa que já estava colada em outra quando a frente
  entrou em combate fica onde está e luta dali, ou só para de avançar.
  Essa regra vale para os dois exércitos.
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
  Cinzas a cada batalha, com um aviso no topo. Ela precisa de 650 XP e de tropas em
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
| Arqueiro | 65 | 92 | 1 | 300 | Apoio à distância |
| Ogro | 100 | 600 | 3 | 900 | Unidade pesada |
| Cavaleiro javali | 90 | 330 | 2 | 600 | Tropa mais rápida, que ataca em investida |
| Dragão | 260 | 1500 | 5 | 2800 | Gigante de fim de jogo; a mordida mais forte do jogo, e passa pela própria linha até a frente |

O **cavaleiro javali** é um goblin montado num javali: tem 30 de dano, a velocidade mais alta do
exército (80) e alcance de lança (50). Depois de correr pelo menos 70 px, o próximo golpe é
uma **investida**: dá o triplo do dano e empurra a tropa ou o chefe atingido 22 px para trás.
Se ficar parado atrás da própria linha, ele perde o embalo. Contra a torre o golpe é sempre
normal. A IA inimiga também o recruta, sobretudo para alcançar arqueiros.

O **dragão** é a tropa de fim de partida: pede 2800 de XP, mais que qualquer tropa, magia
ou o chefe, custa 260 de ouro e ocupa 5 de população. Tem 1500 de vida e anda devagar (30);
curvado para a frente, ataca só com a mordida: 140 de dano em um alvo a cada 1,6 s. Como os
arqueiros, ele não fica preso atrás da própria linha: passa pelos aliados até morder o
inimigo, e as tropas que vêm atrás param nele. Ele tem uma melhoria só sua, **Dragão**, na aba
Melhorias (veja abaixo). A IA inimiga o recruta contra ogros e outros dragões, responde a ele
com arqueiros e, com dragões em campo, compra primeiro essa melhoria.

Os chefes têm 250 de vida. A Fortaleza do Clã, torre padrão, tem 2000 de vida e seu canhão
causa 20 de dano em área por bala. Um teste garante que um chefe sozinho não derruba essa
torre sem defesa.

### Tipos de torre

Na segunda etapa da tela de escolha, o jogador escolhe a torre da partida
([tower_kinds.rs](src/game/tower_kinds.rs)). Cada tipo tem modelo próprio, renderizado no
Blender ([tower_sprites.rs](src/game/tower_sprites.rs)), e seu canhão sai da abertura do
modelo: na Atalaia, de cima do mirante. A escolha vale até ser trocada. O inimigo recebe uma torre sorteada a cada batalha
iniciada pela tela de escolha; reiniciar mantém a mesma.

| Torre | Arma e projétil | Vida | Dano por disparo | Recarga | Alcance | Raio | Reparo próprio |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Fortaleza do Clã | Canhão de ferro; bala de ferro | 2000 | 20 | 1,25 s | 235 | 55 | — |
| Bastião de Pedra | Morteiro de bronze; pedra girando em arco alto | 3000 | 20 | 1,6 s | 220 | 55 | — |
| Atalaia | Balista; virote em linha reta | 1700 | 14 | 0,9 s | 300 | 45 | — |
| Bombarda | Bombarda octogonal; bomba de pavio aceso em arco baixo | 1800 | 36 | 2,1 s | 235 | 75 | — |
| Santuário do Musgo | Cajado de raízes; orbe verde com rastro | 1800 | 16 | 1,25 s | 235 | 55 | 5 por segundo |

O arco é só visual: cada disparo cai no ponto mirado, no mesmo tempo, qualquer que
seja a arma. A explosão tem a cor da arma: fogo, poeira de pedra, lascas ou luz verde.

### Nível e árvore de habilidades das torres

Cada tipo de torre tem nível próprio, de 1 a 20, guardado entre as partidas
([tower_levels.rs](src/game/tower_levels.rs)). Toda batalha encerrada, vencida ou
perdida, rende XP ao tipo de torre com que o jogador lutou; os outros tipos não
mudam. A tela de fim detalha o ganho e enche a barra do nível. Durante a batalha,
a torre não sobe de nível: o nível dá pontos para a árvore de habilidades, e as
melhorias da aba **Torre** continuam valendo.

| Fonte | XP da torre |
| --- | ---: |
| Reputação da batalha (1 por abate de tropa, mais pelos chefes e aranhas) | 1 por ponto |
| Batalha travada | 5 |
| Vitória no Batedor / Guerreiro / Senhor da Guerra | 20 / 40 / 70 |
| Primeira vitória da torre em cada dificuldade | 50 |
| Vitória com a torre acima de 75% de vida | 15 |

Subir do nível N para o seguinte custa 100 + 50 × (N − 1) de XP. Na etapa da torre,
cada carta mostra o nível e a barra de XP do tipo, e o botão **Árvore de
habilidades** abre a árvore daquela torre ([skill_tree.rs](src/game/skill_tree.rs));
o botão avisa quando há pontos livres. Cada nível acima do primeiro rende um ponto.

Cada torre tem sua própria árvore ([skills.rs](src/game/skills.rs)), com três ramos,
**Arma**, **Muralhas** e **Suporte**, de três habilidades cada. A primeira de cada
ramo aceita até 3 pontos, a segunda até 2 e a última, própria da torre, 1. Uma
habilidade abre quando a anterior do ramo está completa. Clique numa habilidade
para gastar um ponto; passe o mouse para ver o que ela faz. **Redefinir pontos**
devolve todos os pontos daquela torre. A árvore inteira custa 18 pontos (nível 19).
As habilidades valem só para a torre do jogador; a torre rival não tem nenhuma.

| Torre | Arma (3 / 2 / 1) | Muralhas (3 / 2 / 1) | Suporte (3 / 2 / 1) |
| --- | --- | --- | --- |
| Fortaleza do Clã | Pólvora fina: +8% de dano · Mira de artilheiro: +15 de alcance · **Salva dupla**: +1 disparo por salva | Pedra talhada: +6% de vida · Pedreiros: +2 de reparo/s · **Última muralha**: uma vez por batalha, abaixo de 25% da vida, recupera 30% | Cofre do clã: +25 de ouro inicial · Oficina: melhorias da torre 8% mais baratas · **Tributo**: +0,5 de ouro/s |
| Bastião de Pedra | Pedras maiores: +8 de raio · Carga pesada: +10% de dano · **Abalo**: cada impacto empurra as tropas atingidas 18 px para trás | Muro duplo: +8% de vida · Argamassa: +2 de reparo/s · **Muralha viva**: abaixo de 50% da vida, o reparo triplica | Pedreira: +25 de ouro inicial · Mestres de obra: melhorias da torre 8% mais baratas · **Quartel**: tropas treinam 15% mais rápido |
| Atalaia | Corda tensa: disparos 6% mais rápidos · Olho de águia: +20 de alcance · **Caçador de chefes**: +50% de dano em chefes e aranhas | Tábuas de carvalho: +6% de vida · Telhado de ardósia: −6% de dano recebido · **Estacas afiadas**: quem golpeia a torre sofre 30% do golpe | Batedores: +25 de ouro inicial · Mensageiros: +0,2 de ouro/s · **Recompensa**: +2 de ouro por inimigo atingido |
| Bombarda | Pólvora negra: +10% de dano · Pavio longo: +10 de raio · **Carga dupla**: a cada terceira salva, o dano dobra | Cintas de ferro: +6% de vida · Paiol blindado: −6% de dano recebido · **Última muralha** | Oficina de pólvora: melhorias da torre 8% mais baratas · Bolsa de guerra: +30 de ouro inicial · **Arsenal**: começa com Área de dano no nível 1 |
| Santuário do Musgo | Espinhos de raiz: +8% de dano · Seiva rápida: disparos 6% mais rápidos · **Raiz sedenta**: a torre recupera 25% do dano que causa | Casca grossa: +6% de vida · Brotos: +2 de reparo/s · **Bosque protetor**: tropas e chefe aliados a até 180 px da torre recuperam 4 de vida/s | Oferendas: +25 de ouro inicial · Seiva dourada: +0,2 de ouro/s · **Raízes do saber**: melhorias das tropas 20% mais baratas |

Os valores das duas primeiras habilidades são por ponto. Os bônus somam-se ao tipo da
torre e às melhorias compradas na batalha.

A última torre jogada volta escolhida na próxima vez. O progresso fica em
`unites_war/perfil.txt`, na pasta de dados do usuário (`~/.local/share` no Linux,
`%APPDATA%` no Windows, `~/Library/Application Support` no macOS). Apague o
arquivo para recomeçar. O renome do clã dos perfis antigos é ignorado. Na web e no
Android, o progresso vale apenas durante a sessão.

### Melhorias

A aba **Melhorias** oferece três níveis de **Armas** (+20% de dano por nível) e
**Armadura** (+20% de vida por nível, preservando a proporção de vida das tropas),
ao custo de 100 / 210 / 320 de ouro, e três níveis de **Dragão**, só para o dragão e
travada até ele ser liberado: a cada nível ele fica 15% maior (altura, largura e
alcance) e ganha 25% de vida e de dano, a 350 / 600 / 850 de ouro. Os dragões que já
estão em campo crescem na hora, mantendo a proporção de vida.
A população permanece em 20; não há melhoria de mineração.

A aba **Torre** oferece cinco melhorias independentes, com três níveis cada,
ao custo de **120 / 220 / 320 de ouro**:

| Melhoria | Efeito por nível |
| --- | --- |
| Tiro múltiplo | +1 bola por salva em dispersão, até quatro, mesmo com um único inimigo |
| Velocidade de ataque | +20% na frequência de disparos |
| Área de dano | +15 no raio da explosão, partindo do raio do tipo de torre |
| Reparo | Recupera 3 de vida por segundo, somados ao reparo do tipo, até o máximo; não revive torres |
| Vida máxima | +200 de vida máxima e atual, preservando o dano já sofrido |

As melhorias de torre não alteram as tropas.

### Herói e magias

Na primeira etapa da tela de escolha, o jogador escolhe o herói da partida. A escolha vale até
ser trocada, inclusive ao reiniciar:

| Herói | Ataque |
| --- | --- |
| Vigia da Mata (arqueiro) | Flechas em arco que preveem o passo do alvo e podem errar |
| Mago das Cinzas | Bolas de fogo, mais lentas, que seguem o alvo até atingi-lo |

Os dois têm os mesmos números (vida, dano, alcance, velocidade e recarga) e as
mesmas melhorias, com nomes do próprio estilo. A bola de fogo some se o alvo
morrer antes de ela chegar. Por enquanto o mago não tem habilidades próprias.

O **herói arqueiro** é liberado com 650 XP e não ocupa população. Ele ergue o arco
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
| Meteoro | Área maior; também danifica a torre rival | 1250 | 32 s |
| Aranha | Invoca na base uma aranha gigante que luta por 40 s | 1600 | 60 s |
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
Com 1600 XP, a aba Magias libera a **Aranha** (tecla `S`): ao usá-la, uma aranha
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
- **O inimigo** também invoca a sua, na base dele, quando junta 1600 XP e o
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
  bloqueiam nem recebem ataques. A queda do ogro, a do cavaleiro javali e a do dragão fazem um baque que treme o chão.
- **Queda da torre:** quando uma torre cai, a batalha segue em câmera lenta por
  2,2 s, com a câmera na ruína e explosões em sequência, antes do painel final.
- **Sons:** explosão, golpe do ogro, corte de lâmina do saqueador, pancada de escudo
  do guardião, estocada de lança com grunhido de javali do cavaleiro, mordida com rosnado do dragão, raio, disparo de flecha (das tropas e do herói arqueiro), bola de fogo do mago, moeda a cada inimigo abatido, nível do herói, desbloqueio, queda da
  torre, o chiado e a mordida da aranha, um clique leve nos botões, abas e cartas da
  interface e o grito de cada tropa ao morrer. Saqueador, arqueiro e guardião dividem o
  grito de goblin, em tons do mais agudo ao mais grave; o ogro solta um gemido rouco antes
  do baque, o cavaleiro cai com o grito de goblin junto ao guincho do javali e o dragão solta um rugido longo e grave. Os sons dos chefes (disparo, bola de fogo e grito de morte) tocam mais graves
  que os das tropas. Eles são gerados por [build_sounds.py](tools/build_sounds.py) em
  [assets/audio/](assets/audio/); rode `python3 tools/build_sounds.py` para
  refazê-los.
- **Música:** as três músicas foram feitas no Suno e convertidas de MP3 para OGG Vorbis em
  [assets/audio/](assets/audio/), pois o jogo só lê OGG Vorbis e WAV.

  | Onde toca | Música | Arquivo | Duração | Volume |
  | --- | --- | --- | ---: | ---: |
  | Menu e escolha da fase | Sunlit Path | `sunlit_path.ogg` | 163 s | −19 LUFS |
  | Batalhas de dia | March of the Sun | `march_of_the_sun.ogg` | 184 s | −16,7 LUFS |
  | Batalhas da fase noturna | Contained Tension | `contained_tension.ogg` | 117 s | −16,6 LUFS |

  O menu fica cerca de 2,5 dB abaixo das batalhas, para soar tranquilo. Cada uma toca em
  loop; as músicas se cruzam em 2 s quando a batalha começa ou acaba, e as Configurações
  mantêm a música da tela de onde foram abertas ([impact.rs](src/game/impact.rs)). A música
  tem volume próprio na aba Áudio das Configurações. Para trocar uma delas, converta o MP3
  ajustando o volume (`volume`) até o nível da tabela, com um fade curto nas pontas
  para o loop não estalar. Exemplo para a música do dia (`st` é a duração menos 0,05 s):

  ```sh
  ffmpeg -i "March of the Sun.mp3" -map 0:a -map_metadata -1 \
    -af "volume=-1.8dB,afade=t=in:d=0.02,afade=t=out:st=184.11:d=0.02" \
    -ar 44100 -c:a libvorbis -q:a 4 assets/audio/march_of_the_sun.ogg
  ```

  "Contained Tension" termina ainda soando, então ela leva um fade de 1 s no fim
  (`afade=t=out:st=116.2:d=1.0`) para não cortar seco quando volta ao início.

## Editar a arte no Blender

As fontes editáveis (`.blend`, GLBs, prévias e vídeos) ficam em [fontes/](fontes/),
uma pasta por assunto. O que o jogo embute fica em [assets/](assets/), por categoria:

| Pasta em `assets/` | Conteúdo |
| --- | --- |
| `unidades/<tropa>/` | quadros de espera, corrida e ataque (`frames.rs`); a morte fica em `queda/` |
| `herois/arqueiro/`, `herois/mago/` | quadros dos heróis |
| `criaturas/aranha/` | a aranha gigante |
| `torres/` | uma imagem por tipo e lado (`sprites.rs`); `armas/` tem as armas e os projéteis das torres (`armas.rs`) |
| `projeteis/` | `flecha/` das tropas, `flecha_heroi/` e `bola_de_fogo/` do mago |
| `cenario/floresta/` | fundo em faixas e o rio |
| `cenario/floresta_noite/` | o mesmo fundo à noite, com meia-lua, estrelas e fogueiras |
| `interface/icones/` | ícones da barra lateral |
| `audio/` | efeitos e música |

Edite e salve as fontes antes de exportar:

| Conteúdo | Fonte editável | Exportador em `tools/` |
| --- | --- | --- |
| Saqueador | [fontes/goblin_saqueador/soldado_de_campanha.blend](fontes/goblin_saqueador/soldado_de_campanha.blend); o `Attack` é feito por [animate_troop_attacks.py](tools/animate_troop_attacks.py) e o `Idle` por [animate_troop_idles.py](tools/animate_troop_idles.py) (os dois com a opção `--save`) | [export_goblin_sprites.py](tools/export_goblin_sprites.py) |
| Arqueiro goblin, guardião e ogro | [fontes/tropas/tropas_de_campanha.blend](fontes/tropas/tropas_de_campanha.blend); as ações `Ogro_Idle` e `Ogro_Attack` são feitas por [animate_ogre.py](tools/animate_ogre.py), `Arqueiro_Attack` e `Guardiao_Attack` por [animate_troop_attacks.py](tools/animate_troop_attacks.py), e `Arqueiro_Idle` e `Guardiao_Idle` por [animate_troop_idles.py](tools/animate_troop_idles.py) (todos com a opção `--save`) | [export_character_sprites.py](tools/export_character_sprites.py), grupo `troops` |
| Herói arqueiro, Vigia da Mata | [fontes/arqueiro_heroi/vigia_da_mata.blend](fontes/arqueiro_heroi/vigia_da_mata.blend); `Heroi_Idle` e o início e o fim de `Heroi_Attack` são virados para a direção da corrida por [animate_hero.py](tools/animate_hero.py) (opção `--save`, uma única vez) | [export_character_sprites.py](tools/export_character_sprites.py), grupo `hero` |
| Dragão (vida, corrida, ataque e queda) | [fontes/dragao/dragao.blend](fontes/dragao/dragao.blend), feito do zero por [build_dragon.py](tools/build_dragon.py); prévia em [fontes/dragao/dragao.png](fontes/dragao/dragao.png). O esqueleto usa os nomes de ossos dos goblins, mais `Jaw`, `Tail.0`–`Tail.6` e as asas `WingArm`/`WingTip`. [animate_dragon.py](tools/animate_dragon.py) grava `Dragao_Idle`, `Dragao_Run`, `Dragao_Attack` e `Dragao_Death` no arquivo (opção `--save`); rode-o de novo depois de refazer o modelo | [export_character_sprites.py](tools/export_character_sprites.py) `-- --group dragon --size 256`, que gera `frames.rs` e também `queda/death.rs` |
| Mago das Cinzas | [fontes/mago/mago_animado.blend](fontes/mago/mago_animado.blend) | [export_character_sprites.py](tools/export_character_sprites.py), grupo `mage` |
| Bola de fogo do mago | [fontes/mago/fogo.blend](fontes/mago/fogo.blend) | [export_fireball.py](tools/export_fireball.py) |
| Cavaleiro javali (vida, corrida, ataque e queda) | [fontes/cavaleiro_javali/cavaleiro_javali.blend](fontes/cavaleiro_javali/cavaleiro_javali.blend), feito por [build_boar_knight.py](tools/build_boar_knight.py); [animate_boar_knight.py](tools/animate_boar_knight.py) refaz só o `Attack` no arquivo salvo, a partir das poses de `build_boar_knight.py` (opção `--save`) | [export_boar_knight.py](tools/export_boar_knight.py) (quadros e `manifest.json`), depois `python3 tools/import_boar_knight.py` (gera `frames.rs` e `queda/death.rs`) |
| Mortes das tropas | [fontes/tropas/quedas/quedas_de_campanha.blend](fontes/tropas/quedas/quedas_de_campanha.blend) | [animate_troop_deaths.py](tools/animate_troop_deaths.py), opção `--sprites` (quadros) ou `--rust` (só os `death.rs`) |
| Aranha gigante | [fontes/aranha/aranha.blend](fontes/aranha/aranha.blend), feito por [animate_spider.py](tools/animate_spider.py) a partir da cena `Aranha - Dark` | [export_spider.py](tools/export_spider.py) |
| Flecha dos arqueiros e do herói | [fontes/flecha/flecha.blend](fontes/flecha/flecha.blend) | [build_arrow.py](tools/build_arrow.py), opção `--export` (voo das tropas) |
| Floresta (fundo, sem as torres) | [fontes/floresta/bosque_de_campanha.blend](fontes/floresta/bosque_de_campanha.blend) | [export_forest_sprites.py](tools/export_forest_sprites.py) |
| Floresta à noite | a mesma cena; [export_night_forest.py](tools/export_night_forest.py) troca o céu, as luzes e o sol pela meia-lua, acrescenta estrelas e fogueiras só na memória e chama o exportador da floresta | [export_night_forest.py](tools/export_night_forest.py) |
| Armas e projéteis das torres | [fontes/torres/armas.blend](fontes/torres/armas.blend), feito por [build_tower_weapons.py](tools/build_tower_weapons.py); o canhão da Fortaleza vem de [fontes/canhao/source.blend](fontes/canhao/source.blend) | [build_tower_weapons.py](tools/build_tower_weapons.py) |
| Torres, uma por tipo | Fortaleza: as coleções `08 - Torre do cla` e `09 - Torre rival` de `bosque_de_campanha.blend`; demais tipos: [build_tower_kinds.py](tools/build_tower_kinds.py), com cópia editável em [fontes/torres/torres.blend](fontes/torres/torres.blend) | [build_tower_kinds.py](tools/build_tower_kinds.py) |

Os goblins (saqueador, arqueiro, guardião e cavaleiro, com o javali) usam materiais
procedurais `Goblins | ...` feitos por [style_troops.py](tools/style_troops.py), com a mesma
receita dos materiais `Ogro | ...` do ogro: variação de tom, sombra nas cavidades, bordas gastas
no metal e no couro, veio na madeira e trama no tecido e no pelo, a partir da cor de cada peça.
Rode-o com `--save` em `soldado_de_campanha.blend`, `tropas_de_campanha.blend`,
`quedas/quedas_de_campanha.blend` e `cavaleiro_javali.blend`; ele não muda o ogro. Ao refazer
o cavaleiro do zero com `build_boar_knight.py`, rode-o de novo.

Exporte apenas o conteúdo alterado. Para tropas e herói:

```sh
blender --background examples/unites_war/fontes/tropas/tropas_de_campanha.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/export_character_sprites.py -- --group troops
blender --background examples/unites_war/fontes/arqueiro_heroi/vigia_da_mata.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/export_character_sprites.py -- --group hero
blender --background examples/unites_war/fontes/mago/mago_animado.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/export_character_sprites.py -- --group mage
```

O mago ainda não tem animação parada; enquanto não houver uma ação `Mago_Idle`,
o exportador usa o primeiro quadro do ataque. A bola de fogo é renderizada de 45°
acima a 45° abaixo da horizontal, em três giros da chama que o jogo alterna para
ela tremular:

```sh
blender --background examples/unites_war/fontes/mago/fogo.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/export_fireball.py
```

A aranha tem um esqueleto simples, criado por `animate_spider.py`: corpo,
abdômen, presas, pedipalpos e um osso por perna, no quadril. As ações
`Aranha_Idle`, `Aranha_Run`, `Aranha_Attack` e `Aranha_Death` marcam a mordida e
a queda do corpo com o marcador `Impacto`; a caminhada guarda o tamanho do passo
na propriedade `stride_height_ratio`, que o jogo usa para os pés não deslizarem. Ajuste-as em `aranha.blend` e exporte:

```sh
blender --background examples/unites_war/fontes/aranha/aranha.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/export_spider.py
```

Rodar `animate_spider.py` de novo refaz `aranha.blend` do zero e descarta ajustes
feitos à mão.

Ao editar a flecha, trabalhe na malha `Flecha do bosque` em modo de edição. O encaixe fica na origem e a ponta em X = 1. Os dois comandos acima ajustam a malha ao comprimento da flecha de cada arco e preservam o instante de soltura. O grupo `hero` também renderiza a flecha do herói em voo (`assets/projeteis/flecha_heroi/voo_*.png`), na mesma cena e com a mesma luz do arco, para que ela não mude ao ser disparada; use `--clips flight` para refazer só esses quadros. Para atualizar a aparência em voo das flechas das tropas:

```sh
blender --background examples/unites_war/fontes/flecha/flecha.blend \
  --python-exit-code 1 --python examples/unites_war/tools/build_arrow.py -- --export
```

Para o saqueador ou cenário:

```sh
blender --background examples/unites_war/fontes/goblin_saqueador/soldado_de_campanha.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/export_goblin_sprites.py -- \
  --output examples/unites_war/assets/unidades/goblin_saqueador
blender --background examples/unites_war/fontes/floresta/bosque_de_campanha.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/export_forest_sprites.py -- \
  --output examples/unites_war/assets/cenario/floresta
blender --background examples/unites_war/fontes/floresta/bosque_de_campanha.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/export_night_forest.py -- \
  --output examples/unites_war/assets/cenario/floresta_noite
```

Esses exportadores preservam o `.blend` e geram PNGs, manifestos e referências
Rust. Use `--samples` após `--` para ajustar a qualidade. Depois, recompile para
incorporar os novos sprites:

```sh
cargo build --release --bin unites_war
```

As torres são renderizadas à parte, sobre o mesmo cenário e com a mesma câmera do
fundo: cada tipo, nas duas bases, vira um PNG com transparência em
[assets/torres/](assets/torres/). O chão recebe a sombra da torre e o resto da
floresta recorta a torre onde está na frente. Por isso, o fundo é exportado sem
as torres. Os modelos do Bastião, da Atalaia, da Bombarda e do Santuário são
criados pelo próprio script, que também grava `sprites.rs` com a altura do
canhão e da barra de vida de cada tipo. Depois de mudar a floresta ou um
modelo, rode os dois:

```sh
blender --background examples/unites_war/fontes/floresta/bosque_de_campanha.blend \
  --python-exit-code 1 \
  --python examples/unites_war/tools/build_tower_kinds.py -- \
  --output examples/unites_war/assets/torres
```

`torres.blend` é uma cópia para consulta e edição: o script recria os modelos a
cada execução, então ajustes duradouros devem ir para as funções `build_*` dele.

As armas das outras torres seguem o canhão: pivô no centro de uma tela de 128
pixels do jogo e os mesmos 21 ângulos de mira. O script também renderiza os
projéteis (a pedra em 8 giros, o virote nos 21 ângulos) e grava `armas.rs`, com a
distância do pivô à boca de cada arma:

```sh
blender --background --factory-startup --python-exit-code 1 \
  --python examples/unites_war/tools/build_tower_weapons.py
```

O canhão e a bola ficam em [fontes/canhao/source.blend](fontes/canhao/source.blend),
com GLBs separados. [build_cannon.py](tools/build_cannon.py) recria os modelos e
as imagens usadas pelo jogo (`fortaleza_NNN.png` e `bala.png`, em `assets/torres/armas/`); o exportador da floresta oculta os canhões fixos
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

Os ícones de espada, escudo e cadeado ficam em [assets/interface/icones/](assets/interface/icones/).
A origem e os prompts de geração estão em [generation.json](assets/interface/icones/generation.json).

## Validação

```sh
cargo test -p unites_war
cargo clippy -p unites_war --all-targets -- -D warnings
```

Os testes cobrem combate, projéteis, formação, população, progressão, melhorias,
IA, interface, pausa e recuperação do herói.

Referência de mecânicas: [Clan Wars — Goblins Forest](https://www.kongregate.com/en/games/ffgameplayer/clan-wars-goblins-forest).
